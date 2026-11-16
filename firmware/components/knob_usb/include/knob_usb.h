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

/* Queues one input report for the device task and returns false when the queue is full or the report is too long.
 * The report carries the count of downs that its sender read, and the device task discards it unsent after a later down.
 * A discarded report changes no counter, because its sender reads the changed count of downs. */
bool knob_usb_hid_report(uint8_t report_id, const uint8_t *report, uint8_t length, uint32_t downs);

/* Reports whether a host has configured the device and the bus runs without a suspend. */
bool knob_usb_ready(void);

/* Counts the input reports that the host took since the start, wrapping at the end of the range. */
uint32_t knob_usb_taken(void);

/* Counts the times that the host left or suspended the bus, which empties the report queue each time. */
uint32_t knob_usb_downs(void);

/* Counts the input reports that the bus failed to deliver. */
uint32_t knob_usb_failed(void);

#ifdef __cplusplus
}
#endif
