#include <stdatomic.h>
#include <string.h>

#include "esp_check.h"
#include "esp_private/usb_phy.h"
#include "freertos/FreeRTOS.h"
#include "freertos/queue.h"
#include "freertos/task.h"
#include "tusb.h"
#include "device/dcd.h"
#include "device/usbd_pvt.h"

#include "knob_usb.h"
#include "usb_descriptors.h"

#define DEVICE_PORT 1
#define TASK_STACK_BYTES 4096
#define TASK_PRIORITY 5
#define REPORT_QUEUE_LENGTH 16
#define TASK_WAIT_MILLISECONDS 1
#define SERIAL_QUEUE_LENGTH 40
#define MIDI_QUEUE_LENGTH 16

typedef struct {
    /* The count of downs when the report entered the queue, so a report of an earlier link never leaves. */
    uint32_t downs;
    /* The count of abandonments when the report entered the queue, so a report that its sender abandoned never leaves. */
    uint32_t abandons;
    uint8_t id;
    uint8_t length;
    uint8_t bytes[KNOB_USB_REPORT_CAPACITY];
} report_t;

typedef struct {
    /* The count of departures when the chunk entered its queue. */
    uint32_t departures;
    uint8_t length;
    uint8_t bytes[KNOB_USB_SERIAL_CHUNK];
} chunk_t;

typedef struct {
    /* The count of downs when the packets entered the queue. */
    uint32_t downs;
    uint8_t count;
    uint8_t packets[KNOB_USB_MIDI_PACKETS][4];
} midi_set_t;

static const char *TAG = "knob_usb";

static QueueHandle_t s_reports;
static TaskHandle_t s_task;
static atomic_uint s_taken;
static atomic_uint s_downs;
static atomic_uint s_failed;
static QueueHandle_t s_serial_in;
static QueueHandle_t s_serial_out;
static atomic_uint s_departures;
static atomic_bool s_serial_open;
/* The line state that the device task saw last, which only that task reads and writes. */
static bool s_serial_was_open;
static QueueHandle_t s_midi;
static atomic_uint s_midi_failed;
/* Whether a host holds the instrument interface, which the device task sets at each round and clears at each down. */
static atomic_bool s_midi_open;
/* The count of downs that the report in the input endpoint carries, which only the device task reads and writes. */
static uint32_t s_endpoint_downs;
/* The count of reports that the sender abandoned after its delivery limit. */
static atomic_uint s_abandons;
/* The count of abandonments that the report in the input endpoint carries, which only the device task reads and writes. */
static uint32_t s_endpoint_abandons;
/* Whether the device task counted the down of the present configuration, which a bus reset and a departure clear.
 * A suspend leaves it, because the stack reports the suspend in its own readiness. */
static atomic_bool s_configured;
/* The set that the device task writes and the count of its packets that left, which only that task reads and writes. */
static midi_set_t s_midi_set;
static uint8_t s_midi_sent;
static bool s_midi_holding;
/* The report that the stack refused, which the device task offers again at each later round while it still counts.
 * Only the device task reads and writes both. */
static report_t s_held;
static bool s_holding;

/* Runs on the device task, which also moves the chunks, so no chunk of the earlier program moves after the reset. */
static void serial_departure(void)
{
    atomic_fetch_add(&s_departures, 1);
    atomic_store(&s_serial_open, false);
    s_serial_was_open = false;
    if (s_serial_in != NULL) {
        xQueueReset(s_serial_in);
    }
    if (s_serial_out != NULL) {
        xQueueReset(s_serial_out);
    }
    tud_cdc_read_flush();
    (void)tud_cdc_write_clear();
}

/* Runs on the device task, which also takes reports from the queue.
 * A report can still enter after the reset when its sender read the counts before the down, so each report carries its count. */
static void link_down(void)
{
    atomic_fetch_add(&s_downs, 1);
    atomic_store(&s_midi_open, false);
    if (s_reports != NULL) {
        xQueueReset(s_reports);
    }
}

/* Runs on the device task, so the senders on other tasks read the state of the interface without a call of the stack. */
static void midi_look(void)
{
    atomic_store(&s_midi_open, atomic_load(&s_configured) && tud_ready() && tud_midi_mounted());
}

/* A bus reset clears the configuration and the report in the endpoint without a callback, and the host then sets a configuration again.
 * Each configuration counts a down, so a report that a reset dropped counts as lost.
 * The stack marks the device configured before this callback, so the port counts as ready once that down counted. */
void tud_mount_cb(void)
{
    link_down();
    atomic_store(&s_configured, true);
    midi_look();
}

/* Runs in the interrupt of the bus for each event, so it touches one atomic flag alone.
 * The device task clears the configuration of a bus reset later and without a callback, so the readiness ends here at once. */
void tud_event_hook_cb(uint8_t rhport, uint32_t eventid, bool in_isr)
{
    (void)rhport;
    (void)in_isr;
    if (eventid == DCD_EVENT_BUS_RESET) {
        atomic_store(&s_configured, false);
    }
}

void tud_umount_cb(void)
{
    atomic_store(&s_configured, false);
    link_down();
}

void tud_suspend_cb(bool remote_wakeup_en)
{
    (void)remote_wakeup_en;
    link_down();
}

/* Whether a report still counts for its sender: its link holds, and the sender abandoned no report since it queued this one. */
static bool report_counts(uint32_t downs, uint32_t abandons)
{
    return downs == atomic_load(&s_downs) && abandons == atomic_load(&s_abandons);
}

/* A report in the endpoint survives a suspend and an abandonment, so its late outcome counts only while it still counts. */
void tud_hid_report_complete_cb(uint8_t instance, uint8_t const *report, uint16_t length)
{
    (void)instance;
    (void)report;
    (void)length;
    if (report_counts(s_endpoint_downs, s_endpoint_abandons)) {
        atomic_fetch_add(&s_taken, 1);
    }
}

void tud_hid_report_failed_cb(uint8_t instance, hid_report_type_t report_type, uint8_t const *report,
                              uint16_t transferred)
{
    (void)instance;
    (void)report_type;
    (void)report;
    (void)transferred;
    if (report_counts(s_endpoint_downs, s_endpoint_abandons)) {
        atomic_fetch_add(&s_failed, 1);
    }
}

/* Moves the bytes of the serial interface between the bus and both serial queues.
 * A chunk of an earlier program leaves the outgoing queue unsent, and the bus takes a chunk only whole. */
static void serial_step(void)
{
    chunk_t chunk;
    bool open = tud_cdc_connected();
    if (s_serial_was_open && !open) {
        serial_departure();
    }
    s_serial_was_open = open;
    atomic_store(&s_serial_open, open);
    while (open && tud_cdc_available() > 0 && uxQueueSpacesAvailable(s_serial_in) > 0) {
        chunk.departures = atomic_load(&s_departures);
        chunk.length = (uint8_t)tud_cdc_read(chunk.bytes, sizeof chunk.bytes);
        (void)xQueueSend(s_serial_in, &chunk, 0);
    }
    while (xQueuePeek(s_serial_out, &chunk, 0) == pdTRUE) {
        if (chunk.departures == atomic_load(&s_departures)) {
            if (!open || tud_cdc_write_available() < chunk.length) {
                break;
            }
            (void)tud_cdc_write(chunk.bytes, chunk.length);
        }
        (void)xQueueReceive(s_serial_out, &chunk, 0);
    }
    if (open) {
        (void)tud_cdc_write_flush();
    }
}

/* Writes the held set of the instrument interface, and takes the next current set when it holds none.
 * A set whose first packet left keeps its remaining packets for the next round, so a note-off follows its note-on.
 * A set of an earlier link, a set without a host on the interface, and a set without room for its first packet drop and count. */
static void midi_step(void)
{
    midi_look();
    if (s_midi_holding && s_midi_set.downs != atomic_load(&s_downs)) {
        s_midi_holding = false;
    }
    while (!s_midi_holding) {
        if (xQueueReceive(s_midi, &s_midi_set, 0) != pdTRUE) {
            return;
        }
        if (s_midi_set.downs != atomic_load(&s_downs)) {
            /* A down took the host of the set before it left, so the set counts as one that found no host. */
            atomic_fetch_add(&s_midi_failed, 1);
            continue;
        }
        if (!tud_midi_mounted()) {
            atomic_fetch_add(&s_midi_failed, 1);
            continue;
        }
        s_midi_holding = true;
        s_midi_sent = 0;
    }
    uint32_t written = tud_midi_packet_write_n(s_midi_set.packets[s_midi_sent], s_midi_set.count - s_midi_sent);
    if (written == 0 && s_midi_sent == 0) {
        atomic_fetch_add(&s_midi_failed, 1);
        s_midi_holding = false;
        return;
    }
    s_midi_sent = (uint8_t)(s_midi_sent + written);
    if (s_midi_sent >= s_midi_set.count) {
        s_midi_holding = false;
    }
}

/* Runs one round of the device task, which the host cases of the component also run.
 * A report of an earlier link or an abandoned report leaves the queue unsent before the next host arrives, and no counter changes.
 * Its sender already reads the changed count of downs or abandoned it, so a count would fall on the delivery after it. */
static void device_step(void)
{
    report_t report;
    tud_task_ext(TASK_WAIT_MILLISECONDS, false);
    if (s_holding && !report_counts(s_held.downs, s_held.abandons)) {
        s_holding = false;
    }
    while (xQueuePeek(s_reports, &report, 0) == pdTRUE && !report_counts(report.downs, report.abandons)) {
        (void)xQueueReceive(s_reports, &report, 0);
    }
    /* The event hook ends the configuration at the end of a bus reset before the stack does, so no held report meets the reset itself. */
    if (atomic_load(&s_configured) && tud_mounted() && tud_hid_ready()) {
        if (!s_holding && xQueueReceive(s_reports, &s_held, 0) == pdTRUE) {
            s_holding = report_counts(s_held.downs, s_held.abandons);
        }
        if (s_holding) {
            /* A host that sets and clears a halt of the endpoint leaves its claim set without an armed report, and the stack then refuses every report.
             * This task alone claims the endpoint, inside each send, so a claim of the ready endpoint here is that one, and the release ends it.
             * The stack releases only a claim without a busy endpoint, so the call changes nothing otherwise. */
            (void)usbd_edpt_release(DEVICE_PORT, KNOB_USB_ENDPOINT_HID_IN);
            /* Only an accepted report stamps the endpoint and leaves the hold.
             * The stack refuses a report while a bus reset holds the endpoints closed, and the end of the reset drops the held report with its one down.
             * A report that the stack keeps refusing waits for the delivery limit of its sender, which abandons it, so a refusal counts nowhere. */
            if (tud_hid_report(s_held.id, s_held.bytes, s_held.length)) {
                s_endpoint_downs = s_held.downs;
                s_endpoint_abandons = s_held.abandons;
                s_holding = false;
            }
        }
    }
    midi_step();
    serial_step();
}

static void device_task(void *argument)
{
    (void)argument;
    while (true) {
        device_step();
    }
}

esp_err_t knob_usb_start(const uint8_t *report_descriptor, size_t length)
{
    if (s_task != NULL) {
        return ESP_OK;
    }
    ESP_RETURN_ON_FALSE(report_descriptor != NULL, ESP_ERR_INVALID_ARG, TAG, "report descriptor is absent");
    ESP_RETURN_ON_FALSE(length == KNOB_USB_HID_REPORT_BYTES, ESP_ERR_INVALID_SIZE, TAG,
                        "report descriptor has the wrong length");
    knob_usb_serve_report_descriptor(report_descriptor);
    s_reports = xQueueCreate(REPORT_QUEUE_LENGTH, sizeof(report_t));
    ESP_RETURN_ON_FALSE(s_reports != NULL, ESP_ERR_NO_MEM, TAG, "create report queue failed");
    s_serial_in = xQueueCreate(SERIAL_QUEUE_LENGTH, sizeof(chunk_t));
    s_serial_out = xQueueCreate(SERIAL_QUEUE_LENGTH, sizeof(chunk_t));
    ESP_RETURN_ON_FALSE(s_serial_in != NULL && s_serial_out != NULL, ESP_ERR_NO_MEM, TAG,
                        "create serial queues failed");
    s_midi = xQueueCreate(MIDI_QUEUE_LENGTH, sizeof(midi_set_t));
    ESP_RETURN_ON_FALSE(s_midi != NULL, ESP_ERR_NO_MEM, TAG, "create instrument queue failed");

    usb_phy_handle_t phy = NULL;
    const usb_phy_config_t phy_config = {
        .controller = USB_PHY_CTRL_OTG,
        .target = USB_PHY_TARGET_UTMI,
        .otg_mode = USB_OTG_MODE_DEVICE,
        .otg_speed = USB_PHY_SPEED_HIGH,
    };
    ESP_RETURN_ON_ERROR(usb_new_phy(&phy_config, &phy), TAG, "start USB transceiver failed");

    const tusb_rhport_init_t init = {
        .role = TUSB_ROLE_DEVICE,
        .speed = TUSB_SPEED_HIGH,
    };
    ESP_RETURN_ON_FALSE(tusb_init(DEVICE_PORT, &init), ESP_FAIL, TAG, "start TinyUSB failed");
    ESP_RETURN_ON_FALSE(
        xTaskCreate(device_task, "knob_usb", TASK_STACK_BYTES, NULL, TASK_PRIORITY, &s_task) == pdPASS,
        ESP_ERR_NO_MEM, TAG, "create device task failed");
    return ESP_OK;
}

bool knob_usb_mounted(void)
{
    return s_task != NULL && tud_mounted();
}

bool knob_usb_ready(void)
{
    return s_task != NULL && atomic_load(&s_configured) && tud_ready();
}

uint32_t knob_usb_taken(void)
{
    return atomic_load(&s_taken);
}

uint32_t knob_usb_downs(void)
{
    return atomic_load(&s_downs);
}

uint32_t knob_usb_failed(void)
{
    return atomic_load(&s_failed);
}

bool knob_usb_midi_send(const uint8_t *packets, size_t count, uint32_t downs)
{
    if (s_midi == NULL || packets == NULL || count == 0 || count > KNOB_USB_MIDI_PACKETS) {
        return false;
    }
    if (!atomic_load(&s_midi_open)) {
        /* A set that finds no host on the interface counts as dropped, as the count promises. */
        atomic_fetch_add(&s_midi_failed, 1);
        return false;
    }
    midi_set_t set = {.downs = downs, .count = (uint8_t)count};
    memcpy(set.packets, packets, count * sizeof set.packets[0]);
    if (xQueueSend(s_midi, &set, 0) != pdTRUE) {
        /* A set that finds no room in the queue counts as dropped too. */
        atomic_fetch_add(&s_midi_failed, 1);
        return false;
    }
    return true;
}

uint32_t knob_usb_midi_failed(void)
{
    return atomic_load(&s_midi_failed);
}

void knob_usb_hid_abandon(void)
{
    atomic_fetch_add(&s_abandons, 1);
}

bool knob_usb_hid_report(uint8_t report_id, const uint8_t *report, uint8_t length, uint32_t downs)
{
    if (s_reports == NULL || report == NULL || length > KNOB_USB_REPORT_CAPACITY) {
        return false;
    }
    report_t item = {.downs = downs, .abandons = atomic_load(&s_abandons), .id = report_id, .length = length};
    memcpy(item.bytes, report, length);
    return xQueueSend(s_reports, &item, 0) == pdTRUE;
}

bool knob_usb_serial_open(void)
{
    return atomic_load(&s_serial_open);
}

uint32_t knob_usb_serial_departures(void)
{
    return atomic_load(&s_departures);
}

size_t knob_usb_serial_read(uint8_t *bytes, size_t capacity, uint32_t *departures)
{
    chunk_t chunk;
    if (s_serial_in == NULL || bytes == NULL || departures == NULL ||
        xQueueReceive(s_serial_in, &chunk, 0) != pdTRUE) {
        return 0;
    }
    size_t count = chunk.length < capacity ? chunk.length : capacity;
    memcpy(bytes, chunk.bytes, count);
    *departures = chunk.departures;
    return count;
}

/* Only the device task takes chunks out, so the room that the check found stays for every chunk of the write. */
bool knob_usb_serial_write(const uint8_t *bytes, size_t length, uint32_t departures)
{
    if (s_serial_out == NULL || (bytes == NULL && length > 0) || !atomic_load(&s_serial_open) ||
        departures != atomic_load(&s_departures)) {
        return false;
    }
    size_t chunks = (length + KNOB_USB_SERIAL_CHUNK - 1) / KNOB_USB_SERIAL_CHUNK;
    if (chunks > uxQueueSpacesAvailable(s_serial_out)) {
        return false;
    }
    chunk_t chunk = {.departures = departures};
    for (size_t offset = 0; offset < length; offset += KNOB_USB_SERIAL_CHUNK) {
        size_t count = length - offset < KNOB_USB_SERIAL_CHUNK ? length - offset : KNOB_USB_SERIAL_CHUNK;
        chunk.length = (uint8_t)count;
        memcpy(chunk.bytes, bytes + offset, count);
        if (xQueueSend(s_serial_out, &chunk, 0) != pdTRUE) {
            return false;
        }
    }
    return true;
}
