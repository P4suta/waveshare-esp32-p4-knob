/* Runs the USB component on the host with a scripted bus and a queue of the host. */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "knob_usb.c"

#define QUEUE_CAPACITY 32
#define ITEM_LIMIT 64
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

static struct queue_t queue_storage;
static int task_storage;

/* The bus that a case scripts. */
static struct {
    bool mounted;
    bool suspended;
    bool refuses;
    /* The callback that the next round of the device task runs, as TinyUSB runs its callbacks on that task. */
    void (*event)(void);
    /* The sender that queues a report when the device task finds the queue empty after its discard and before its receive. */
    void (*late)(void);
    uint32_t late_stamp;
    unsigned int sent;
    uint8_t sent_ids[SENT_LIMIT];
} bus;

QueueHandle_t xQueueCreate(UBaseType_t length, UBaseType_t item_bytes)
{
    if (length > QUEUE_CAPACITY || item_bytes > ITEM_LIMIT) {
        return NULL;
    }
    memset(&queue_storage, 0, sizeof queue_storage);
    queue_storage.length = length;
    queue_storage.item_bytes = item_bytes;
    return &queue_storage;
}

BaseType_t xQueueSend(QueueHandle_t queue, const void *item, TickType_t wait)
{
    (void)wait;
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

bool tud_hid_ready(void)
{
    return tud_ready();
}

bool tud_hid_report(uint8_t report_id, const void *report, uint16_t length)
{
    (void)report;
    (void)length;
    if (bus.refuses) {
        return false;
    }
    if (bus.sent < SENT_LIMIT) {
        bus.sent_ids[bus.sent] = report_id;
    }
    bus.sent += 1;
    return true;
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

static void host_arrives(void)
{
    bus.mounted = true;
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

static void start(void)
{
    s_task = NULL;
    s_reports = NULL;
    atomic_store(&s_taken, 0);
    atomic_store(&s_downs, 0);
    atomic_store(&s_failed, 0);
    memset(&bus, 0, sizeof bus);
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
    REQUIRE(knob_usb_hid_report(2, press, sizeof press, knob_usb_downs()));
    bus.event = host_leaves;
    device_step();
    REQUIRE(knob_usb_downs() == 1);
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
    REQUIRE(knob_usb_taken() == 0 && knob_usb_downs() == 1 && knob_usb_failed() == 0);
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
    bus.suspended = false;
    device_step();
    REQUIRE(bus.sent == 0);
    REQUIRE(knob_usb_failed() == 0);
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

static void a_current_report_that_the_bus_refuses_counts_as_failed(void)
{
    start();
    host_arrives();
    bus.refuses = true;
    REQUIRE(knob_usb_hid_report(2, press, sizeof press, knob_usb_downs()));
    device_step();
    REQUIRE(bus.sent == 0);
    REQUIRE(knob_usb_failed() == 1);
}

static void a_report_longer_than_the_capacity_never_enters_the_queue(void)
{
    start();
    uint8_t long_report[KNOB_USB_REPORT_CAPACITY + 1] = {0};
    REQUIRE(!knob_usb_hid_report(2, long_report, sizeof long_report, knob_usb_downs()));
    REQUIRE(uxQueueMessagesWaiting(s_reports) == 0);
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
    RUN(a_report_stamped_before_a_quick_return_never_leaves);
    RUN(only_the_current_report_behind_a_stale_one_leaves);
    RUN(a_current_report_that_the_bus_refuses_counts_as_failed);
    RUN(a_report_longer_than_the_capacity_never_enters_the_queue);
    return 0;
}
