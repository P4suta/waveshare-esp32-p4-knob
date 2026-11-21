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

/* Abandons the report that the sender counts as lost, which the host may still take later.
 * The late outcome of that report counts nowhere, and the device task discards a report queued before the call unsent. */
void knob_usb_hid_abandon(void);

/* Reports whether a host has configured the device, the device task counted the down of that configuration, and the bus runs without a suspend.
 * A report that the bus refuses ends the readiness until the next configuration, because the bus refuses one only during a reset. */
bool knob_usb_ready(void);

/* Counts the input reports that the host took since the start, wrapping at the end of the range. */
uint32_t knob_usb_taken(void);

/* Counts the times that the host left, suspended, or configured the bus, which empties the report queue each time. */
uint32_t knob_usb_downs(void);

/* Counts the input reports that the bus failed to deliver. */
uint32_t knob_usb_failed(void);

#define KNOB_USB_MIDI_PACKETS 2

/* Queues all event packets of one transition for the instrument interface or none of them.
 * Returns false while no host holds the instrument interface, for a count outside 1 through KNOB_USB_MIDI_PACKETS, or for a full queue, and queues nothing then.
 * The packets carry the count of downs that the sender read, and the device task discards them unsent after a later down. */
bool knob_usb_midi_send(const uint8_t *packets, size_t count, uint32_t downs);

/* Counts the transitions whose packets found no host on the instrument interface, no room in the queue, or no room for their first packet. */
uint32_t knob_usb_midi_failed(void);

#define KNOB_USB_SERIAL_CHUNK 64

/* Reports whether a program on the host holds the serial interface by its line state. */
bool knob_usb_serial_open(void);

/* Counts the departures of the program from the serial interface, which empty both serial queues each time.
 * A program that drops its line state and a bus that goes down both count. */
uint32_t knob_usb_serial_departures(void);

/* Takes the oldest chunk from the program, copies up to `capacity` of its bytes, and returns the count of copied bytes.
 * Returns zero without a chunk, and the chunk names the count of departures at its arrival. */
size_t knob_usb_serial_read(uint8_t *bytes, size_t capacity, uint32_t *departures);

/* Queues the bytes in chunks for the program that the count of departures names.
 * Returns false for another program, a closed interface, or too little room for every chunk, and queues nothing then.
 * The device task discards a chunk whose count differs from the present one before the bus takes it. */
bool knob_usb_serial_write(const uint8_t *bytes, size_t length, uint32_t departures);

#ifdef __cplusplus
}
#endif
