#pragma once

#include <stdbool.h>
#include <stdint.h>

/* The declarations follow TinyUSB 0.21, which the component builds with on the device. */
typedef enum { TUSB_ROLE_DEVICE = 1 } tusb_role_t;
typedef enum { TUSB_SPEED_HIGH = 2 } tusb_speed_t;
typedef enum { HID_REPORT_TYPE_INPUT = 1 } hid_report_type_t;

typedef struct {
    tusb_role_t role;
    tusb_speed_t speed;
} tusb_rhport_init_t;

bool tusb_init(uint8_t rhport, const tusb_rhport_init_t *init);
void tud_task_ext(uint32_t timeout_ms, bool in_isr);
bool tud_mounted(void);
bool tud_ready(void);
bool tud_hid_ready(void);
bool tud_hid_report(uint8_t report_id, const void *report, uint16_t length);
bool tud_cdc_connected(void);
uint32_t tud_cdc_available(void);
uint32_t tud_cdc_read(void *buffer, uint32_t size);
void tud_cdc_read_flush(void);
uint32_t tud_cdc_write(const void *buffer, uint32_t size);
uint32_t tud_cdc_write_flush(void);
uint32_t tud_cdc_write_available(void);
bool tud_cdc_write_clear(void);
bool tud_midi_mounted(void);
uint32_t tud_midi_packet_write_n(const uint8_t packets[], uint32_t n_packets);

void tud_mount_cb(void);
void tud_umount_cb(void);
void tud_suspend_cb(bool remote_wakeup_en);
void tud_event_hook_cb(uint8_t rhport, uint32_t eventid, bool in_isr);
void tud_hid_report_complete_cb(uint8_t instance, uint8_t const *report, uint16_t length);
void tud_hid_report_failed_cb(uint8_t instance, hid_report_type_t report_type, uint8_t const *report,
                              uint16_t transferred);
