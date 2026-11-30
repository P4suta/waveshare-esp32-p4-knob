#pragma once

#include <stdint.h>

enum {
    KNOB_USB_INTERFACE_CDC = 0,
    KNOB_USB_INTERFACE_CDC_DATA,
    KNOB_USB_INTERFACE_HID,
    KNOB_USB_INTERFACE_MIDI,
    KNOB_USB_INTERFACE_MIDI_STREAMING,
    KNOB_USB_INTERFACE_COUNT,
};

/* The input endpoint of the input interface, whose claim the device task releases after a cleared halt. */
#define KNOB_USB_ENDPOINT_HID_IN 0x83

/* Keeps the report descriptor that the input interface returns to the host. */
void knob_usb_serve_report_descriptor(const uint8_t *descriptor);
