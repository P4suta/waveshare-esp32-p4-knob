#include <string.h>

#include "tusb.h"

#include "knob_usb.h"
#include "usb_descriptors.h"

/* The pid.codes test identifiers serve development alone and must change before any distribution. */
#define KNOB_USB_VENDOR 0x1209
#define KNOB_USB_PRODUCT 0x0001
#define KNOB_USB_RELEASE 0x0100

#define ENDPOINT_CDC_NOTIFICATION 0x81
#define ENDPOINT_CDC_OUT 0x02
#define ENDPOINT_CDC_IN 0x82
#define ENDPOINT_HID_IN 0x83
#define ENDPOINT_MIDI_OUT 0x04
#define ENDPOINT_MIDI_IN 0x84

#define CDC_NOTIFICATION_BYTES 8
#define BULK_PACKET_BYTES 512
#define HID_POLL_MILLISECONDS 1
#define BUS_POWER_MILLIAMPERES 500
#define STRING_CAPACITY 32

enum {
    STRING_LANGUAGE = 0,
    STRING_MANUFACTURER,
    STRING_PRODUCT,
    STRING_SERIAL,
    STRING_CDC,
    STRING_HID,
    STRING_MIDI,
    STRING_COUNT,
};

static const tusb_desc_device_t s_device = {
    .bLength = sizeof(tusb_desc_device_t),
    .bDescriptorType = TUSB_DESC_DEVICE,
    .bcdUSB = 0x0200,
    .bDeviceClass = TUSB_CLASS_MISC,
    .bDeviceSubClass = MISC_SUBCLASS_COMMON,
    .bDeviceProtocol = MISC_PROTOCOL_IAD,
    .bMaxPacketSize0 = CFG_TUD_ENDPOINT0_SIZE,
    .idVendor = KNOB_USB_VENDOR,
    .idProduct = KNOB_USB_PRODUCT,
    .bcdDevice = KNOB_USB_RELEASE,
    .iManufacturer = STRING_MANUFACTURER,
    .iProduct = STRING_PRODUCT,
    .iSerialNumber = STRING_SERIAL,
    .bNumConfigurations = 1,
};

static const uint8_t s_hid_report[] = {
    TUD_HID_REPORT_DESC_KEYBOARD(HID_REPORT_ID(KNOB_USB_REPORT_KEYBOARD)),
    TUD_HID_REPORT_DESC_CONSUMER(HID_REPORT_ID(KNOB_USB_REPORT_CONSUMER)),
    TUD_HID_REPORT_DESC_MOUSE(HID_REPORT_ID(KNOB_USB_REPORT_MOUSE)),
};

#define CONFIGURATION_BYTES (TUD_CONFIG_DESC_LEN + TUD_CDC_DESC_LEN + TUD_HID_DESC_LEN + TUD_MIDI_DESC_LEN)

static const uint8_t s_configuration[] = {
    TUD_CONFIG_DESCRIPTOR(1, KNOB_USB_INTERFACE_COUNT, 0, CONFIGURATION_BYTES, 0, BUS_POWER_MILLIAMPERES),
    TUD_CDC_DESCRIPTOR(KNOB_USB_INTERFACE_CDC, STRING_CDC, ENDPOINT_CDC_NOTIFICATION, CDC_NOTIFICATION_BYTES,
                       ENDPOINT_CDC_OUT, ENDPOINT_CDC_IN, BULK_PACKET_BYTES),
    TUD_HID_DESCRIPTOR(KNOB_USB_INTERFACE_HID, STRING_HID, HID_ITF_PROTOCOL_NONE, sizeof(s_hid_report),
                       ENDPOINT_HID_IN, CFG_TUD_HID_EP_BUFSIZE, HID_POLL_MILLISECONDS),
    TUD_MIDI_DESCRIPTOR(KNOB_USB_INTERFACE_MIDI, STRING_MIDI, ENDPOINT_MIDI_OUT, ENDPOINT_MIDI_IN, BULK_PACKET_BYTES),
};

static const char *const s_strings[STRING_COUNT] = {
    [STRING_MANUFACTURER] = "P4 knob firmware",
    [STRING_PRODUCT] = "P4 knob",
    [STRING_SERIAL] = "000000000001",
    [STRING_CDC] = "P4 knob host link",
    [STRING_HID] = "P4 knob input",
    [STRING_MIDI] = "P4 knob controller",
};

const uint8_t *tud_descriptor_device_cb(void)
{
    return (const uint8_t *)&s_device;
}

const uint8_t *tud_descriptor_configuration_cb(uint8_t index)
{
    (void)index;
    return s_configuration;
}

const uint8_t *tud_hid_descriptor_report_cb(uint8_t instance)
{
    (void)instance;
    return s_hid_report;
}

const uint8_t *knob_usb_hid_report_descriptor(size_t *length)
{
    if (length != NULL) {
        *length = sizeof(s_hid_report);
    }
    return s_hid_report;
}

const uint16_t *tud_descriptor_string_cb(uint8_t index, uint16_t language)
{
    static uint16_t s_buffer[STRING_CAPACITY + 1];
    (void)language;

    size_t count = 0;
    if (index == STRING_LANGUAGE) {
        s_buffer[1] = 0x0409;
        count = 1;
    } else if (index < STRING_COUNT && s_strings[index] != NULL) {
        const char *text = s_strings[index];
        count = strlen(text);
        if (count > STRING_CAPACITY) {
            count = STRING_CAPACITY;
        }
        for (size_t i = 0; i < count; i++) {
            s_buffer[i + 1] = (uint16_t)text[i];
        }
    } else {
        return NULL;
    }
    s_buffer[0] = (uint16_t)((TUSB_DESC_STRING << 8) | (2 * count + 2));
    return s_buffer;
}

uint16_t tud_hid_get_report_cb(uint8_t instance, uint8_t report_id, hid_report_type_t report_type, uint8_t *buffer,
                               uint16_t capacity)
{
    (void)instance;
    (void)report_id;
    (void)report_type;
    (void)buffer;
    (void)capacity;
    return 0;
}

void tud_hid_set_report_cb(uint8_t instance, uint8_t report_id, hid_report_type_t report_type, const uint8_t *buffer,
                           uint16_t length)
{
    (void)instance;
    (void)report_id;
    (void)report_type;
    (void)buffer;
    (void)length;
}
