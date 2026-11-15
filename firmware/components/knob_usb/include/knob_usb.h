#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "esp_err.h"

#ifdef __cplusplus
extern "C" {
#endif

#define KNOB_USB_REPORT_KEYBOARD 1
#define KNOB_USB_REPORT_CONSUMER 2
#define KNOB_USB_REPORT_MOUSE 3
#define KNOB_USB_REPORT_CAPACITY 8

/* Starts the high-speed device port with the composite descriptor. */
esp_err_t knob_usb_start(void);

/* Reports whether a host has configured the device. */
bool knob_usb_mounted(void);

/* Queues one input report for the device task and returns false when the queue is full or the report is too long. */
bool knob_usb_hid_report(uint8_t report_id, const uint8_t *report, uint8_t length);

/* Returns the report descriptor of the input interface and writes its length, so another link can serve the same reports. */
const uint8_t *knob_usb_hid_report_descriptor(size_t *length);

#ifdef __cplusplus
}
#endif
