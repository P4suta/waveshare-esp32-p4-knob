/* Runs the USB component on the host with a scripted bus and a queue of the host. */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "knob_usb.c"

#define QUEUE_CAPACITY 48
#define ITEM_LIMIT 96
#define QUEUE_POOL 4
#define SENT_LIMIT 32

#define REQUIRE(condition)                                                    \
    do {                                                                      \
        if (!(condition)) {                                                   \
            fprintf(stderr, "%s:%d: %s\n", __FILE__, __LINE__, #condition); \
            exit(1);                                                          \
        }                                                                     \
    } while (0)

struct queue_t {
    UBaseType_t length;
    UBaseType_t item_bytes;
    UBaseType_t head;
    UBaseType_t count;
    unsigned char items[QUEUE_CAPACITY * ITEM_LIMIT];
};

static struct queue_t queue_pool[QUEUE_POOL];
static unsigned int queues_made;
static int task_storage;

/* The bus that a case scripts. */
static struct {
    bool mounted;
    bool suspended;
    bool refuses;
    /* A host that polls the input endpoint only when the case says so, so each report keeps the endpoint busy until then. */
    bool slow;
    bool busy;
    /* The claim of the input endpoint, which each send takes and each completion ends, and which a cleared halt leaves set. */
    bool claimed;
    uint8_t released_endpoint;
    /* The callback that the next round of the device task runs, as TinyUSB runs its callbacks on that task. */
    void (*event)(void);
    /* The sender that queues a report when the device task finds the queue empty after its discard and before its receive. */
    void (*late)(void);
    uint32_t late_stamp;
    unsigned int sent;
    uint8_t sent_ids[SENT_LIMIT];
    /* The line state of the serial interface, which a program on the host sets while it holds the interface. */
    bool dtr;
    uint8_t cdc_rx[256];
    uint32_t cdc_rx_length;
    uint8_t cdc_tx[256];
    uint32_t cdc_tx_length;
    uint32_t tx_room;
    /* Runs once inside the next queue send, as the device task can run between a check and a send. */
    void (*before_send)(void);
    /* Whether a program on the host holds the instrument interface, and the packets that its stream still takes. */
    bool midi_mounted;
    uint32_t midi_room;
    unsigned int midi_written;
    uint8_t midi[SENT_LIMIT][4];
} bus;

QueueHandle_t xQueueCreate(UBaseType_t length, UBaseType_t item_bytes)
{
    if (length > QUEUE_CAPACITY || item_bytes > ITEM_LIMIT || queues_made == QUEUE_POOL) {
        return NULL;
    }
    struct queue_t *queue = &queue_pool[queues_made];
    queues_made += 1;
    memset(queue, 0, sizeof *queue);
    queue->length = length;
    queue->item_bytes = item_bytes;
    return queue;
}

BaseType_t xQueueSend(QueueHandle_t queue, const void *item, TickType_t wait)
{
    (void)wait;
    void (*before)(void) = bus.before_send;
    bus.before_send = NULL;
    if (before != NULL) {
        before();
    }
    if (queue->count == queue->length) {
        return pdFALSE;
    }
    UBaseType_t slot = (queue->head + queue->count) % queue->length;
    memcpy(&queue->items[slot * queue->item_bytes], item, queue->item_bytes);
    queue->count += 1;
    return pdTRUE;
}

BaseType_t xQueuePeek(QueueHandle_t queue, void *item, TickType_t wait)
{
    (void)wait;
    if (queue->count == 0) {
        void (*late)(void) = bus.late;
        bus.late = NULL;
        if (late != NULL) {
            late();
        }
        return pdFALSE;
    }
    memcpy(item, &queue->items[queue->head * queue->item_bytes], queue->item_bytes);
    return pdTRUE;
}

BaseType_t xQueueReceive(QueueHandle_t queue, void *item, TickType_t wait)
{
    if (xQueuePeek(queue, item, wait) == pdFALSE) {
        return pdFALSE;
    }
    queue->head = (queue->head + 1) % queue->length;
    queue->count -= 1;
    return pdTRUE;
}

BaseType_t xQueueReset(QueueHandle_t queue)
{
    queue->head = 0;
    queue->count = 0;
    return pdPASS;
}

UBaseType_t uxQueueMessagesWaiting(QueueHandle_t queue)
{
    return queue->count;
}

UBaseType_t uxQueueSpacesAvailable(QueueHandle_t queue)
{
    return queue->length - queue->count;
}

BaseType_t xTaskCreate(TaskFunction_t function, const char *name, uint32_t stack_bytes, void *argument,
                       UBaseType_t priority, TaskHandle_t *handle)
{
    (void)function;
    (void)name;
    (void)stack_bytes;
    (void)argument;
    (void)priority;
    *handle = (TaskHandle_t)(void *)&task_storage;
    return pdPASS;
}

esp_err_t usb_new_phy(const usb_phy_config_t *config, usb_phy_handle_t *handle)
{
    (void)config;
    *handle = NULL;
    return ESP_OK;
}

bool tusb_init(uint8_t rhport, const tusb_rhport_init_t *init)
{
    (void)rhport;
    (void)init;
    return true;
}

void knob_usb_serve_report_descriptor(const uint8_t *descriptor)
{
    (void)descriptor;
}

void tud_task_ext(uint32_t timeout_ms, bool in_isr)
{
    (void)timeout_ms;
    (void)in_isr;
    void (*event)(void) = bus.event;
    bus.event = NULL;
    if (event != NULL) {
        event();
    }
}

bool tud_mounted(void)
{
    return bus.mounted;
}

bool tud_ready(void)
{
    return bus.mounted && !bus.suspended;
}

/* The stack reports the input endpoint as ready while it holds no report. */
bool tud_hid_ready(void)
{
    return tud_ready() && !bus.busy;
}

/* The stack claims the endpoint for each send and refuses a send while a claim holds it. */
bool tud_hid_report(uint8_t report_id, const void *report, uint16_t length)
{
    (void)report;
    (void)length;
    if (bus.refuses || bus.claimed) {
        return false;
    }
    if (bus.sent < SENT_LIMIT) {
        bus.sent_ids[bus.sent] = report_id;
    }
    bus.sent += 1;
    bus.busy = bus.slow;
    bus.claimed = bus.slow;
    return true;
}

/* The stack ends a claim that no armed report holds. */
bool usbd_edpt_release(uint8_t rhport, uint8_t ep_addr)
{
    REQUIRE(rhport == DEVICE_PORT);
    if (!bus.claimed || bus.busy) {
        return false;
    }
    bus.claimed = false;
    bus.released_endpoint = ep_addr;
    return true;
}

bool tud_midi_mounted(void)
{
    return bus.midi_mounted;
}

uint32_t tud_midi_packet_write_n(const uint8_t packets[], uint32_t n_packets)
{
    uint32_t written = n_packets < bus.midi_room ? n_packets : bus.midi_room;
    for (uint32_t index = 0; index < written; index++) {
        REQUIRE(bus.midi_written < SENT_LIMIT);
        memcpy(bus.midi[bus.midi_written], packets + 4 * index, 4);
        bus.midi_written += 1;
    }
    bus.midi_room -= written;
    return written;
}

bool tud_cdc_connected(void)
{
    return tud_ready() && bus.dtr;
}

uint32_t tud_cdc_available(void)
{
    return bus.cdc_rx_length;
}

uint32_t tud_cdc_read(void *buffer, uint32_t size)
{
    uint32_t count = size < bus.cdc_rx_length ? size : bus.cdc_rx_length;
    memcpy(buffer, bus.cdc_rx, count);
    memmove(bus.cdc_rx, bus.cdc_rx + count, bus.cdc_rx_length - count);
    bus.cdc_rx_length -= count;
    return count;
}

void tud_cdc_read_flush(void)
{
    bus.cdc_rx_length = 0;
}

uint32_t tud_cdc_write(const void *buffer, uint32_t size)
{
    uint32_t room = sizeof bus.cdc_tx - bus.cdc_tx_length;
    uint32_t count = size < room ? size : room;
    memcpy(bus.cdc_tx + bus.cdc_tx_length, buffer, count);
    bus.cdc_tx_length += count;
    return count;
}

uint32_t tud_cdc_write_flush(void)
{
    return 0;
}

uint32_t tud_cdc_write_available(void)
{
    return bus.tx_room;
}

bool tud_cdc_write_clear(void)
{
    return true;
}

/* A program on the host sends bytes over the serial interface. */
static void host_types(const char *text)
{
    size_t length = strlen(text);
    REQUIRE(bus.cdc_rx_length + length <= sizeof bus.cdc_rx);
    memcpy(bus.cdc_rx + bus.cdc_rx_length, text, length);
    bus.cdc_rx_length += (uint32_t)length;
}

static void host_leaves(void)
{
    bus.mounted = false;
    tud_umount_cb();
}

static void host_suspends(void)
{
    bus.suspended = true;
    tud_suspend_cb(false);
}

/* The stack runs the configuration callback once the host sets a configuration. */
static void host_arrives(void)
{
    bus.mounted = true;
    bus.suspended = false;
    tud_mount_cb();
}

/* The interrupt of the bus hands the reset to the event hook, and the device task clears the configuration later without a callback. */
static void host_resets_the_bus(void)
{
    tud_event_hook_cb(DEVICE_PORT, DCD_EVENT_BUS_RESET, true);
    bus.mounted = false;
}

/* A bus reset clears the configuration, and the host then sets a configuration again. */
static void host_resets_the_bus_and_configures_again(void)
{
    host_resets_the_bus();
    host_arrives();
}

/* The bus ends a suspend, and the component takes no callback for it. */
static void host_resumes(void)
{
    bus.suspended = false;
}

/* A host that breaks the reset recovery time of the bus returns within one round of the device task. */
static void host_leaves_and_returns(void)
{
    host_leaves();
    host_arrives();
}

static const uint8_t descriptor[KNOB_USB_HID_REPORT_BYTES];
static const uint8_t press[3] = {0xE9, 0x00, 0x00};

/* A slow host polls the input endpoint once, which completes the report that the endpoint holds. */
static void host_polls(void)
{
    REQUIRE(bus.busy);
    bus.busy = false;
    bus.claimed = false;
    tud_hid_report_complete_cb(0, press, sizeof press);
}

/* The host sets a halt of the input endpoint and clears it: the stall drops the armed report, and the clear ends the busy bit alone. */
static void host_clears_a_halt(void)
{
    REQUIRE(bus.busy && bus.claimed);
    bus.busy = false;
}

static void start(void)
{
    s_task = NULL;
    s_reports = NULL;
    atomic_store(&s_taken, 0);
    atomic_store(&s_downs, 0);
    atomic_store(&s_failed, 0);
    s_serial_in = NULL;
    s_serial_out = NULL;
    atomic_store(&s_departures, 0);
    atomic_store(&s_serial_open, false);
    s_serial_was_open = false;
    s_midi = NULL;
    atomic_store(&s_midi_failed, 0);
    atomic_store(&s_midi_open, false);
    atomic_store(&s_configured, false);
    s_endpoint_downs = 0;
    atomic_store(&s_abandons, 0);
    s_endpoint_abandons = 0;
    s_midi_holding = false;
    s_midi_sent = 0;
    s_holding = false;
    queues_made = 0;
    memset(&bus, 0, sizeof bus);
    bus.tx_room = 512;
    bus.midi_mounted = true;
    bus.midi_room = 64;
    REQUIRE(knob_usb_start(descriptor, sizeof descriptor) == ESP_OK);
}

static void a_current_report_on_an_up_link_leaves_once(void)
{
    start();
    host_arrives();
    REQUIRE(knob_usb_hid_report(2, press, sizeof press, knob_usb_downs()));
    device_step();
    REQUIRE(bus.sent == 1 && bus.sent_ids[0] == 2);
    device_step();
    REQUIRE(bus.sent == 1);
    REQUIRE(knob_usb_failed() == 0);
}

static void a_departure_empties_a_queued_current_report(void)
{
    start();
    host_arrives();
    uint32_t stamp = knob_usb_downs();
    REQUIRE(knob_usb_hid_report(2, press, sizeof press, stamp));
    bus.event = host_leaves;
    device_step();
    REQUIRE(knob_usb_downs() == stamp + 1);
    REQUIRE(uxQueueMessagesWaiting(s_reports) == 0);
    host_arrives();
    device_step();
    REQUIRE(bus.sent == 0);
}

/* The sender reads the counts, the host leaves, and the report enters the queue after the reset. */
static void a_report_stamped_before_a_departure_leaves_unsent_while_no_host_holds_the_link(void)
{
    start();
    host_arrives();
    uint32_t stamp = knob_usb_downs();
    bus.event = host_leaves;
    device_step();
    REQUIRE(knob_usb_hid_report(2, press, sizeof press, stamp));
    device_step();
    REQUIRE(uxQueueMessagesWaiting(s_reports) == 0);
    REQUIRE(knob_usb_taken() == 0 && knob_usb_downs() == stamp + 1 && knob_usb_failed() == 0);
    host_arrives();
    device_step();
    REQUIRE(bus.sent == 0);
    REQUIRE(knob_usb_failed() == 0);
}

static void a_report_stamped_before_a_suspend_never_leaves_after_the_resume(void)
{
    start();
    host_arrives();
    uint32_t stamp = knob_usb_downs();
    bus.event = host_suspends;
    device_step();
    REQUIRE(knob_usb_hid_report(2, press, sizeof press, stamp));
    device_step();
    bus.event = host_resumes;
    device_step();
    REQUIRE(bus.sent == 0);
    REQUIRE(knob_usb_failed() == 0);
}

/* The stack marks the device configured before it runs the callback that counts the down of the configuration. */
static void a_configuration_counts_as_ready_once_its_down_counted(void)
{
    start();
    bus.mounted = true;
    REQUIRE(!knob_usb_ready());
    tud_mount_cb();
    uint32_t stamp = knob_usb_downs();
    REQUIRE(knob_usb_ready());
    /* The interrupt takes the readiness before the device task clears the configuration. */
    tud_event_hook_cb(DEVICE_PORT, DCD_EVENT_BUS_RESET, true);
    REQUIRE(!knob_usb_ready());
    bus.mounted = false;
    bus.mounted = true;
    REQUIRE(!knob_usb_ready());
    tud_mount_cb();
    REQUIRE(knob_usb_ready() && knob_usb_downs() == stamp + 1);
    host_suspends();
    REQUIRE(!knob_usb_ready());
    host_resumes();
    REQUIRE(knob_usb_ready() && knob_usb_downs() == stamp + 2);
    /* A host that ends the configuration and sets one again without a reset. */
    host_leaves();
    bus.mounted = true;
    REQUIRE(!knob_usb_ready());
    tud_mount_cb();
    REQUIRE(knob_usb_ready());
    /* A host that resets the bus at the end of a suspend, so the end of the suspend reaches the device task first. */
    host_suspends();
    tud_event_hook_cb(DEVICE_PORT, DCD_EVENT_BUS_RESET, true);
    host_resumes();
    REQUIRE(!knob_usb_ready());
}

/* The report waits in the endpoint, and the reset drops it without a completion or a failure. */
static void a_new_configuration_after_a_bus_reset_counts_a_down(void)
{
    start();
    host_arrives();
    uint32_t stamp = knob_usb_downs();
    REQUIRE(knob_usb_hid_report(2, press, sizeof press, stamp));
    device_step();
    REQUIRE(bus.sent == 1);
    bus.event = host_resets_the_bus_and_configures_again;
    device_step();
    REQUIRE(knob_usb_ready());
    REQUIRE(knob_usb_downs() == stamp + 1);
    REQUIRE(knob_usb_taken() == 0 && knob_usb_failed() == 0);
    REQUIRE(bus.sent == 1);
}

static void late_sender(void)
{
    static const uint8_t late_press[3] = {0xEA, 0x00, 0x00};
    REQUIRE(knob_usb_hid_report(1, late_press, sizeof late_press, bus.late_stamp));
}

static void a_report_stamped_before_a_quick_return_never_leaves(void)
{
    start();
    host_arrives();
    bus.late_stamp = knob_usb_downs();
    bus.event = host_leaves_and_returns;
    bus.late = late_sender;
    device_step();
    REQUIRE(bus.sent == 0);
    REQUIRE(knob_usb_failed() == 0);
    REQUIRE(uxQueueMessagesWaiting(s_reports) == 0);
}

static void only_the_current_report_behind_a_stale_one_leaves(void)
{
    start();
    host_arrives();
    uint32_t stamp = knob_usb_downs();
    bus.event = host_leaves;
    device_step();
    REQUIRE(knob_usb_hid_report(1, press, sizeof press, stamp));
    host_arrives();
    REQUIRE(knob_usb_hid_report(2, press, sizeof press, knob_usb_downs()));
    device_step();
    REQUIRE(bus.sent == 1 && bus.sent_ids[0] == 2);
    REQUIRE(knob_usb_failed() == 0);
}

static void a_report_that_the_bus_refuses_waits_and_leaves_once_the_bus_takes_it(void)
{
    start();
    host_arrives();
    bus.refuses = true;
    REQUIRE(knob_usb_hid_report(2, press, sizeof press, knob_usb_downs()));
    device_step();
    REQUIRE(bus.sent == 0);
    REQUIRE(knob_usb_failed() == 0);
    bus.refuses = false;
    device_step();
    REQUIRE(bus.sent == 1 && bus.sent_ids[0] == 2);
    device_step();
    REQUIRE(bus.sent == 1);
    REQUIRE(knob_usb_failed() == 0);
}

/* A refusal of the stack ends no readiness, because no reset or configuration has to follow it. */
static void a_refused_report_counts_nowhere_and_keeps_both_interfaces_ready(void)
{
    start();
    host_arrives();
    REQUIRE(knob_usb_ready());
    bus.refuses = true;
    REQUIRE(knob_usb_hid_report(2, press, sizeof press, knob_usb_downs()));
    device_step();
    REQUIRE(knob_usb_failed() == 0);
    REQUIRE(knob_usb_ready());
    REQUIRE(atomic_load(&s_midi_open));
}

/* The stack closes the endpoints at the start of a bus reset and raises the reset at its end, so a report of that window meets a closed endpoint. */
static void a_report_refused_inside_a_bus_reset_drops_with_the_one_down_of_the_reset(void)
{
    start();
    host_arrives();
    uint32_t stamp = knob_usb_downs();
    bus.refuses = true;
    REQUIRE(knob_usb_hid_report(2, press, sizeof press, stamp));
    device_step();
    device_step();
    REQUIRE(knob_usb_ready() && knob_usb_downs() == stamp && knob_usb_failed() == 0);
    bus.event = host_resets_the_bus;
    device_step();
    REQUIRE(!knob_usb_ready());
    bus.refuses = false;
    host_arrives();
    device_step();
    REQUIRE(bus.sent == 0);
    REQUIRE(knob_usb_downs() == stamp + 1 && knob_usb_failed() == 0);
}

static void a_held_report_that_its_sender_abandoned_never_leaves(void)
{
    start();
    host_arrives();
    bus.refuses = true;
    REQUIRE(knob_usb_hid_report(2, press, sizeof press, knob_usb_downs()));
    device_step();
    knob_usb_hid_abandon();
    bus.refuses = false;
    device_step();
    REQUIRE(bus.sent == 0);
    REQUIRE(knob_usb_hid_report(3, press, sizeof press, knob_usb_downs()));
    device_step();
    REQUIRE(bus.sent == 1 && bus.sent_ids[0] == 3);
}

static void a_report_behind_a_held_one_leaves_after_it(void)
{
    start();
    host_arrives();
    bus.refuses = true;
    REQUIRE(knob_usb_hid_report(1, press, sizeof press, knob_usb_downs()));
    device_step();
    REQUIRE(knob_usb_hid_report(2, press, sizeof press, knob_usb_downs()));
    bus.refuses = false;
    device_step();
    device_step();
    REQUIRE(bus.sent == 2 && bus.sent_ids[0] == 1 && bus.sent_ids[1] == 2);
}

/* A host that sets and clears a halt of the input endpoint leaves the claim of the stack set, which the device task releases before the next report. */
static void a_cleared_halt_releases_its_claim_before_the_next_report_leaves(void)
{
    start();
    host_arrives();
    bus.slow = true;
    REQUIRE(knob_usb_hid_report(2, press, sizeof press, knob_usb_downs()));
    device_step();
    REQUIRE(bus.sent == 1);
    REQUIRE(bus.released_endpoint == 0);
    host_clears_a_halt();
    knob_usb_hid_abandon();
    bus.slow = false;
    REQUIRE(knob_usb_hid_report(3, press, sizeof press, knob_usb_downs()));
    device_step();
    REQUIRE(bus.sent == 2 && bus.sent_ids[1] == 3);
    REQUIRE(bus.released_endpoint == KNOB_USB_ENDPOINT_HID_IN);
    REQUIRE(knob_usb_failed() == 0);
    REQUIRE(knob_usb_ready());
}

/* A report that the stack refuses never stamps the endpoint, so the late completion of an abandoned report counts nowhere. */
static void a_refused_report_leaves_the_stamps_of_the_report_in_the_endpoint(void)
{
    start();
    host_arrives();
    bus.slow = true;
    REQUIRE(knob_usb_hid_report(2, press, sizeof press, knob_usb_downs()));
    device_step();
    knob_usb_hid_abandon();
    bus.busy = false;
    bus.refuses = true;
    REQUIRE(knob_usb_hid_report(2, press, sizeof press, knob_usb_downs()));
    device_step();
    REQUIRE(knob_usb_failed() == 0);
    uint32_t taken = knob_usb_taken();
    tud_hid_report_complete_cb(0, press, sizeof press);
    REQUIRE(knob_usb_taken() == taken);
}

static void a_report_longer_than_the_capacity_never_enters_the_queue(void)
{
    start();
    uint8_t long_report[KNOB_USB_REPORT_CAPACITY + 1] = {0};
    REQUIRE(!knob_usb_hid_report(2, long_report, sizeof long_report, knob_usb_downs()));
    REQUIRE(uxQueueMessagesWaiting(s_reports) == 0);
}

/* A program on the host opens the serial interface, and the next round of the device task reads its line state. */
static void program_opens(void)
{
    host_arrives();
    bus.dtr = true;
    device_step();
    REQUIRE(knob_usb_serial_open());
}

static void program_leaves(void)
{
    bus.dtr = false;
    device_step();
}

static const uint8_t *bytes_of(const char *text)
{
    return (const uint8_t *)text;
}

static void serial_bytes_from_the_program_reach_the_reader_in_order(void)
{
    start();
    program_opens();
    host_types("hello");
    device_step();
    uint8_t got[KNOB_USB_SERIAL_CHUNK];
    uint32_t departures = 99;
    REQUIRE(knob_usb_serial_read(got, sizeof got, &departures) == 5);
    REQUIRE(memcmp(got, "hello", 5) == 0);
    REQUIRE(departures == knob_usb_serial_departures());
    REQUIRE(knob_usb_serial_read(got, sizeof got, &departures) == 0);
}

static void a_departure_drops_the_bytes_of_the_earlier_program(void)
{
    start();
    program_opens();
    host_types("half");
    device_step();
    host_types("rest");
    program_leaves();
    REQUIRE(knob_usb_serial_departures() == 1);
    REQUIRE(!knob_usb_serial_open());
    uint8_t got[KNOB_USB_SERIAL_CHUNK];
    uint32_t departures = 0;
    REQUIRE(knob_usb_serial_read(got, sizeof got, &departures) == 0);
    REQUIRE(bus.cdc_rx_length == 0);
}

static void a_chunk_queued_before_a_departure_never_reaches_the_bus(void)
{
    start();
    program_opens();
    bus.tx_room = 0;
    REQUIRE(knob_usb_serial_write(bytes_of("old"), 3, knob_usb_serial_departures()));
    device_step();
    program_leaves();
    bus.tx_room = 512;
    program_opens();
    REQUIRE(bus.cdc_tx_length == 0);
}

static void a_write_for_an_earlier_program_is_refused(void)
{
    start();
    program_opens();
    uint32_t stamp = knob_usb_serial_departures();
    program_leaves();
    program_opens();
    REQUIRE(!knob_usb_serial_write(bytes_of("old"), 3, stamp));
    device_step();
    REQUIRE(bus.cdc_tx_length == 0);
}

static void program_leaves_inside_a_write(void)
{
    program_leaves();
}

static void a_chunk_that_slips_past_a_departure_never_reaches_the_bus(void)
{
    start();
    program_opens();
    bus.before_send = program_leaves_inside_a_write;
    (void)knob_usb_serial_write(bytes_of("old"), 3, knob_usb_serial_departures());
    program_opens();
    device_step();
    REQUIRE(bus.cdc_tx_length == 0);
}

static void a_write_without_a_program_or_room_fails_whole(void)
{
    start();
    host_arrives();
    device_step();
    REQUIRE(!knob_usb_serial_write(bytes_of("lost"), 4, knob_usb_serial_departures()));
    program_opens();
    static uint8_t huge[(SERIAL_QUEUE_LENGTH + 1) * KNOB_USB_SERIAL_CHUNK];
    REQUIRE(!knob_usb_serial_write(huge, sizeof huge, knob_usb_serial_departures()));
    REQUIRE(uxQueueMessagesWaiting(s_serial_out) == 0);
}

static void a_bus_departure_counts_as_a_departure_of_the_program(void)
{
    start();
    program_opens();
    host_types("half");
    device_step();
    bus.event = host_leaves;
    device_step();
    REQUIRE(knob_usb_serial_departures() == 1);
    uint8_t got[KNOB_USB_SERIAL_CHUNK];
    uint32_t departures = 0;
    REQUIRE(knob_usb_serial_read(got, sizeof got, &departures) == 0);
}

static void a_write_for_the_present_program_reaches_the_bus_in_order(void)
{
    start();
    program_opens();
    static uint8_t frame[3 * KNOB_USB_SERIAL_CHUNK / 2];
    for (size_t index = 0; index < sizeof frame; index += 1) {
        frame[index] = (uint8_t)index;
    }
    REQUIRE(knob_usb_serial_write(frame, sizeof frame, knob_usb_serial_departures()));
    device_step();
    REQUIRE(bus.cdc_tx_length == sizeof frame);
    REQUIRE(memcmp(bus.cdc_tx, frame, sizeof frame) == 0);
}

/* The note-on and the note-off of one note on channel 10. */
static const uint8_t kick[2][4] = {{0x09, 0x99, 36, 100}, {0x08, 0x89, 36, 64}};

static void a_pair_reaches_the_instrument_stream_whole_and_in_order(void)
{
    start();
    host_arrives();
    REQUIRE(knob_usb_midi_send(kick[0], 2, knob_usb_downs()));
    device_step();
    REQUIRE(bus.midi_written == 2);
    REQUIRE(memcmp(bus.midi, kick, sizeof kick) == 0);
    device_step();
    REQUIRE(bus.midi_written == 2);
    REQUIRE(knob_usb_midi_failed() == 0);
}

static void a_pair_that_finds_room_for_its_note_on_alone_sends_its_note_off_next(void)
{
    start();
    host_arrives();
    bus.midi_room = 1;
    REQUIRE(knob_usb_midi_send(kick[0], 2, knob_usb_downs()));
    device_step();
    REQUIRE(bus.midi_written == 1);
    device_step();
    REQUIRE(bus.midi_written == 1);
    bus.midi_room = 4;
    device_step();
    REQUIRE(bus.midi_written == 2);
    REQUIRE(memcmp(bus.midi, kick, sizeof kick) == 0);
    REQUIRE(knob_usb_midi_failed() == 0);
}

static void a_set_without_room_for_its_first_packet_or_without_a_host_drops_and_counts(void)
{
    start();
    host_arrives();
    bus.midi_room = 0;
    REQUIRE(knob_usb_midi_send(kick[0], 2, knob_usb_downs()));
    device_step();
    REQUIRE(knob_usb_midi_failed() == 1);
    bus.midi_room = 4;
    device_step();
    REQUIRE(bus.midi_written == 0);
    bus.midi_mounted = false;
    REQUIRE(knob_usb_midi_send(kick[1], 1, knob_usb_downs()));
    device_step();
    REQUIRE(knob_usb_midi_failed() == 2);
    bus.midi_mounted = true;
    device_step();
    REQUIRE(bus.midi_written == 0);
}

/* The device task saw the interface without a host, so the sender learns of it before anything enters the queue. */
static void a_set_while_no_host_holds_the_instrument_interface_is_refused(void)
{
    start();
    host_arrives();
    bus.midi_mounted = false;
    device_step();
    REQUIRE(!knob_usb_midi_send(kick[1], 1, knob_usb_downs()));
    REQUIRE(uxQueueMessagesWaiting(s_midi) == 0);
    bus.midi_mounted = true;
    device_step();
    REQUIRE(knob_usb_midi_send(kick[1], 1, knob_usb_downs()));
    device_step();
    REQUIRE(bus.midi_written == 1);
    host_leaves();
    REQUIRE(!knob_usb_midi_send(kick[1], 1, knob_usb_downs()));
    host_arrives();
    host_suspends();
    device_step();
    REQUIRE(!knob_usb_midi_send(kick[1], 1, knob_usb_downs()));
    REQUIRE(uxQueueMessagesWaiting(s_midi) == 0);
    REQUIRE(knob_usb_midi_failed() == 3);
    REQUIRE(!knob_usb_midi_send(kick[1], 0, knob_usb_downs()));
    REQUIRE(knob_usb_midi_failed() == 3);
}

/* The report waits in the endpoint across a suspend, and the host takes it after the end of the suspend. */
static void a_completion_of_a_report_from_before_a_down_counts_nowhere(void)
{
    start();
    host_arrives();
    REQUIRE(knob_usb_hid_report(2, press, sizeof press, knob_usb_downs()));
    device_step();
    REQUIRE(bus.sent == 1);
    uint32_t taken = knob_usb_taken();
    host_suspends();
    host_resumes();
    tud_hid_report_complete_cb(0, press, sizeof press);
    REQUIRE(knob_usb_taken() == taken);
    tud_hid_report_failed_cb(0, HID_REPORT_TYPE_INPUT, press, 0);
    REQUIRE(knob_usb_failed() == 0);
    REQUIRE(knob_usb_hid_report(2, press, sizeof press, knob_usb_downs()));
    device_step();
    REQUIRE(bus.sent == 2);
    tud_hid_report_complete_cb(0, press, sizeof press);
    REQUIRE(knob_usb_taken() == taken + 1);
}

/* A slow host keeps the report in the endpoint until the delivery limit of the sender abandons it, and then takes it. */
static void the_late_completion_of_an_abandoned_report_counts_nowhere(void)
{
    start();
    host_arrives();
    bus.slow = true;
    REQUIRE(knob_usb_hid_report(2, press, sizeof press, knob_usb_downs()));
    device_step();
    REQUIRE(bus.sent == 1);
    uint32_t taken = knob_usb_taken();
    knob_usb_hid_abandon();
    REQUIRE(knob_usb_hid_report(2, press, sizeof press, knob_usb_downs()));
    device_step();
    REQUIRE(bus.sent == 1);
    host_polls();
    REQUIRE(knob_usb_taken() == taken);
    device_step();
    REQUIRE(bus.sent == 2);
    host_polls();
    REQUIRE(knob_usb_taken() == taken + 1);
}

/* A host that never polls holds the first report, and each later report waits behind it until its sender abandons it. */
static void reports_abandoned_behind_a_busy_endpoint_leave_room_in_the_queue_and_never_leave(void)
{
    start();
    host_arrives();
    bus.slow = true;
    REQUIRE(knob_usb_hid_report(2, press, sizeof press, knob_usb_downs()));
    device_step();
    knob_usb_hid_abandon();
    for (int index = 0; index < 2 * REPORT_QUEUE_LENGTH; index++) {
        REQUIRE(knob_usb_hid_report(2, press, sizeof press, knob_usb_downs()));
        device_step();
        knob_usb_hid_abandon();
    }
    uint32_t taken = knob_usb_taken();
    host_polls();
    device_step();
    REQUIRE(bus.sent == 1);
    REQUIRE(knob_usb_taken() == taken);
    REQUIRE(knob_usb_hid_report(2, press, sizeof press, knob_usb_downs()));
    device_step();
    REQUIRE(bus.sent == 2);
}

static void a_set_stamped_before_a_down_never_reaches_the_instrument_stream(void)
{
    start();
    host_arrives();
    uint32_t before = knob_usb_downs();
    bus.event = host_leaves_and_returns;
    device_step();
    REQUIRE(knob_usb_midi_send(kick[0], 2, before));
    device_step();
    REQUIRE(bus.midi_written == 0);
    bus.midi_room = 1;
    REQUIRE(knob_usb_midi_send(kick[0], 2, knob_usb_downs()));
    device_step();
    REQUIRE(bus.midi_written == 1);
    bus.event = host_leaves_and_returns;
    bus.midi_room = 4;
    device_step();
    REQUIRE(bus.midi_written == 1);
}

static void a_set_of_no_packet_or_of_too_many_or_past_a_full_queue_is_refused(void)
{
    start();
    host_arrives();
    REQUIRE(!knob_usb_midi_send(kick[0], 0, knob_usb_downs()));
    REQUIRE(!knob_usb_midi_send(kick[0], KNOB_USB_MIDI_PACKETS + 1, knob_usb_downs()));
    for (int index = 0; index < MIDI_QUEUE_LENGTH; index++) {
        REQUIRE(knob_usb_midi_send(kick[0], 2, knob_usb_downs()));
    }
    REQUIRE(!knob_usb_midi_send(kick[0], 2, knob_usb_downs()));
}

/* A set waits in the queue while the bus suspends, and the device task discards it for the down of the suspend. */
static void a_set_that_a_down_discards_counts_as_dropped(void)
{
    start();
    host_arrives();
    REQUIRE(knob_usb_midi_send(kick[0], 2, knob_usb_downs()));
    uint32_t dropped = knob_usb_midi_failed();
    bus.event = host_suspends;
    device_step();
    REQUIRE(bus.midi_written == 0);
    REQUIRE(knob_usb_midi_failed() == dropped + 1);
}

/* A set that finds the queue full counts as dropped, as the count promises. */
static void a_set_past_a_full_queue_counts_as_dropped(void)
{
    start();
    host_arrives();
    for (int index = 0; index < MIDI_QUEUE_LENGTH; index++) {
        REQUIRE(knob_usb_midi_send(kick[0], 2, knob_usb_downs()));
    }
    uint32_t dropped = knob_usb_midi_failed();
    REQUIRE(!knob_usb_midi_send(kick[0], 2, knob_usb_downs()));
    REQUIRE(knob_usb_midi_failed() == dropped + 1);
}

#define RUN(name)                         \
    do {                                  \
        name();                           \
        printf("case %s passed\n", #name); \
    } while (0)

int main(void)
{
    RUN(a_current_report_on_an_up_link_leaves_once);
    RUN(a_departure_empties_a_queued_current_report);
    RUN(a_report_stamped_before_a_departure_leaves_unsent_while_no_host_holds_the_link);
    RUN(a_report_stamped_before_a_suspend_never_leaves_after_the_resume);
    RUN(a_configuration_counts_as_ready_once_its_down_counted);
    RUN(a_new_configuration_after_a_bus_reset_counts_a_down);
    RUN(a_report_stamped_before_a_quick_return_never_leaves);
    RUN(only_the_current_report_behind_a_stale_one_leaves);
    RUN(a_report_that_the_bus_refuses_waits_and_leaves_once_the_bus_takes_it);
    RUN(a_refused_report_counts_nowhere_and_keeps_both_interfaces_ready);
    RUN(a_report_refused_inside_a_bus_reset_drops_with_the_one_down_of_the_reset);
    RUN(a_held_report_that_its_sender_abandoned_never_leaves);
    RUN(a_report_behind_a_held_one_leaves_after_it);
    RUN(a_cleared_halt_releases_its_claim_before_the_next_report_leaves);
    RUN(a_refused_report_leaves_the_stamps_of_the_report_in_the_endpoint);
    RUN(a_report_longer_than_the_capacity_never_enters_the_queue);
    RUN(serial_bytes_from_the_program_reach_the_reader_in_order);
    RUN(a_departure_drops_the_bytes_of_the_earlier_program);
    RUN(a_chunk_queued_before_a_departure_never_reaches_the_bus);
    RUN(a_write_for_an_earlier_program_is_refused);
    RUN(a_chunk_that_slips_past_a_departure_never_reaches_the_bus);
    RUN(a_write_without_a_program_or_room_fails_whole);
    RUN(a_bus_departure_counts_as_a_departure_of_the_program);
    RUN(a_write_for_the_present_program_reaches_the_bus_in_order);
    RUN(a_pair_reaches_the_instrument_stream_whole_and_in_order);
    RUN(a_pair_that_finds_room_for_its_note_on_alone_sends_its_note_off_next);
    RUN(a_set_without_room_for_its_first_packet_or_without_a_host_drops_and_counts);
    RUN(a_set_while_no_host_holds_the_instrument_interface_is_refused);
    RUN(a_completion_of_a_report_from_before_a_down_counts_nowhere);
    RUN(the_late_completion_of_an_abandoned_report_counts_nowhere);
    RUN(reports_abandoned_behind_a_busy_endpoint_leave_room_in_the_queue_and_never_leave);
    RUN(a_set_stamped_before_a_down_never_reaches_the_instrument_stream);
    RUN(a_set_of_no_packet_or_of_too_many_or_past_a_full_queue_is_refused);
    RUN(a_set_past_a_full_queue_counts_as_dropped);
    RUN(a_set_that_a_down_discards_counts_as_dropped);
    return 0;
}
