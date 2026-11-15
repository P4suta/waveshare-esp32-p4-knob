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
    uint8_t id;
    uint8_t length;
    uint8_t bytes[KNOB_USB_REPORT_CAPACITY];
} report_t;

static const char *TAG = "knob_usb";

static QueueHandle_t s_reports;
static TaskHandle_t s_task;

static void device_task(void *argument)
{
    (void)argument;
    report_t report;
    while (true) {
        tud_task_ext(TASK_WAIT_MILLISECONDS, false);
        if (tud_mounted() && tud_hid_ready() && xQueueReceive(s_reports, &report, 0) == pdTRUE) {
            tud_hid_report(report.id, report.bytes, report.length);
        }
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

bool knob_usb_hid_report(uint8_t report_id, const uint8_t *report, uint8_t length)
{
    if (s_reports == NULL || report == NULL || length > KNOB_USB_REPORT_CAPACITY) {
        return false;
    }
    report_t item = {.id = report_id, .length = length};
    memcpy(item.bytes, report, length);
    return xQueueSend(s_reports, &item, 0) == pdTRUE;
}
