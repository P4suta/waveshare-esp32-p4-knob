#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "esp_err.h"

#ifdef __cplusplus
extern "C" {
#endif

#define KNOB_USB_REPORT_CAPACITY 8
#define KNOB_USB_HID_REPORT_BYTES 171

/* Starts the high-speed device port with the composite descriptor.
 * The input interface serves the given report descriptor, which has to hold KNOB_USB_HID_REPORT_BYTES bytes and outlive the port. */
esp_err_t knob_usb_start(const uint8_t *report_descriptor, size_t length);

/* Reports whether a host has configured the device. */
bool knob_usb_mounted(void);

/* Queues one input report for the device task and returns false when the queue is full or the report is too long. */
bool knob_usb_hid_report(uint8_t report_id, const uint8_t *report, uint8_t length);

#ifdef __cplusplus
}
#endif
