#include <stdatomic.h>
#include <string.h>

#include "esp_check.h"
#include "esp_private/usb_phy.h"
#include "freertos/FreeRTOS.h"
#include "freertos/queue.h"
#include "freertos/task.h"
#include "tusb.h"

#include "knob_usb.h"
#include "usb_descriptors.h"

#define DEVICE_PORT 1
#define TASK_STACK_BYTES 4096
#define TASK_PRIORITY 5
#define REPORT_QUEUE_LENGTH 16
#define TASK_WAIT_MILLISECONDS 1

typedef struct {
    /* The count of downs when the report entered the queue, so a report of an earlier link never leaves. */
    uint32_t downs;
    uint8_t id;
    uint8_t length;
    uint8_t bytes[KNOB_USB_REPORT_CAPACITY];
} report_t;

static const char *TAG = "knob_usb";

static QueueHandle_t s_reports;
static TaskHandle_t s_task;
static atomic_uint s_taken;
static atomic_uint s_downs;
static atomic_uint s_failed;

/* Runs on the device task, which also takes reports from the queue.
 * A report can still enter after the reset when its sender read the counts before the down, so each report carries its count. */
static void link_down(void)
{
    atomic_fetch_add(&s_downs, 1);
    if (s_reports != NULL) {
        xQueueReset(s_reports);
    }
}

void tud_umount_cb(void)
{
    link_down();
}

void tud_suspend_cb(bool remote_wakeup_en)
{
    (void)remote_wakeup_en;
    link_down();
}

void tud_hid_report_complete_cb(uint8_t instance, uint8_t const *report, uint16_t length)
{
    (void)instance;
    (void)report;
    (void)length;
    atomic_fetch_add(&s_taken, 1);
}

void tud_hid_report_failed_cb(uint8_t instance, hid_report_type_t report_type, uint8_t const *report,
                              uint16_t transferred)
{
    (void)instance;
    (void)report_type;
    (void)report;
    (void)transferred;
    atomic_fetch_add(&s_failed, 1);
}

/* Runs one round of the device task, which the host cases of the component also run.
 * A report of an earlier link leaves the queue unsent before the next host arrives, and no counter changes.
 * Its sender already reads the changed count of downs, so a count would fall on the delivery after it. */
static void device_step(void)
{
    report_t report;
    tud_task_ext(TASK_WAIT_MILLISECONDS, false);
    while (xQueuePeek(s_reports, &report, 0) == pdTRUE && report.downs != atomic_load(&s_downs)) {
        (void)xQueueReceive(s_reports, &report, 0);
    }
    if (tud_mounted() && tud_hid_ready() && xQueueReceive(s_reports, &report, 0) == pdTRUE &&
        report.downs == atomic_load(&s_downs) && !tud_hid_report(report.id, report.bytes, report.length)) {
        atomic_fetch_add(&s_failed, 1);
    }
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
    return s_task != NULL && tud_ready();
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

bool knob_usb_hid_report(uint8_t report_id, const uint8_t *report, uint8_t length, uint32_t downs)
{
    if (s_reports == NULL || report == NULL || length > KNOB_USB_REPORT_CAPACITY) {
        return false;
    }
    report_t item = {.downs = downs, .id = report_id, .length = length};
    memcpy(item.bytes, report, length);
    return xQueueSend(s_reports, &item, 0) == pdTRUE;
}
