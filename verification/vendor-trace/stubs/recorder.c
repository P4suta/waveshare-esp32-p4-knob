#include "recorder.h"

#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "driver/gpio.h"
#include "driver/i2c_master.h"
#include "esp_lcd_mipi_dsi.h"
#include "esp_lcd_panel_interface.h"
#include "freertos/FreeRTOS.h"
#include "freertos/task.h"

#define ANSWER_CAPACITY 16
#define ANSWER_BYTES 16

struct i2c_master_dev_t {
    uint16_t address;
    uint32_t hertz;
};

typedef struct {
    uint8_t bytes[ANSWER_BYTES];
    size_t length;
} answer_t;

static bool muted;
static bool wrote_section;
static answer_t answers[ANSWER_CAPACITY];
static size_t first_answer;
static size_t answer_count;
static unsigned failing_writes;
static unsigned failing_reads;

static void stop(const char *reason)
{
    fflush(stdout);
    fprintf(stderr, "trace harness: %s\n", reason);
    exit(EXIT_FAILURE);
}

static void line(const char *format, ...) __attribute__((format(printf, 1, 2)));

static void line(const char *format, ...)
{
    if (muted) {
        return;
    }
    va_list arguments;
    va_start(arguments, format);
    vprintf(format, arguments);
    va_end(arguments);
}

void trace_section(const char *name)
{
    script_require_spent();
    printf("%s[%s]\n", wrote_section ? "\n" : "", name);
    wrote_section = true;
}

void trace_mute(bool mute)
{
    muted = mute;
}

void trace_bytes(const uint8_t *bytes, size_t length)
{
    for (size_t index = 0; index < length; index++) {
        line(" %02x", bytes[index]);
    }
}

esp_err_t trace_write_outcome(void)
{
    if (failing_writes > 0) {
        failing_writes--;
        line(" failed\n");
        return ESP_FAIL;
    }
    line("\n");
    return ESP_OK;
}

esp_err_t trace_read_outcome(uint8_t *bytes, size_t length)
{
    if (failing_reads > 0) {
        failing_reads--;
        line(" failed\n");
        return ESP_FAIL;
    }
    if (answer_count == 0) {
        stop("a driver read more often than the script answers");
    }
    const answer_t *answer = &answers[first_answer];
    if (answer->length != length) {
        stop("a driver read a length that the script doesn't answer");
    }
    memcpy(bytes, answer->bytes, length);
    first_answer = (first_answer + 1) % ANSWER_CAPACITY;
    answer_count--;
    line(" =");
    trace_bytes(bytes, length);
    line("\n");
    return ESP_OK;
}

void trace_result(esp_err_t result)
{
    const char *name = NULL;
    switch (result) {
    case ESP_OK:
        name = "ok";
        break;
    case ESP_FAIL:
        name = "fail";
        break;
    case ESP_ERR_NO_MEM:
        name = "no memory";
        break;
    case ESP_ERR_INVALID_ARG:
        name = "invalid argument";
        break;
    case ESP_ERR_INVALID_STATE:
        name = "invalid state";
        break;
    case ESP_ERR_NOT_SUPPORTED:
        name = "not supported";
        break;
    case ESP_ERR_TIMEOUT:
        name = "timeout";
        break;
    case ESP_ERR_INVALID_RESPONSE:
        name = "invalid response";
        break;
    default:
        stop("a driver returned a result without a name");
    }
    line("result %s\n", name);
}

void script_answer(const uint8_t *bytes, size_t length)
{
    if (answer_count == ANSWER_CAPACITY || length > ANSWER_BYTES) {
        stop("the script holds more answers than the recorder stores");
    }
    answer_t *answer = &answers[(first_answer + answer_count) % ANSWER_CAPACITY];
    memcpy(answer->bytes, bytes, length);
    answer->length = length;
    answer_count++;
}

void script_failed_writes(unsigned count)
{
    failing_writes = count;
}

void script_failed_reads(unsigned count)
{
    failing_reads = count;
}

void script_require_spent(void)
{
    if (answer_count != 0 || failing_writes != 0 || failing_reads != 0) {
        stop("a section left a scripted answer or failure unused");
    }
}

void vTaskDelay(TickType_t ticks)
{
    if (ticks > 0) {
        line("wait %u\n", (unsigned)ticks);
    }
}

esp_err_t gpio_config(const gpio_config_t *config)
{
    for (int pin = 0; pin < 64; pin++) {
        if ((config->pin_bit_mask & (1ULL << pin)) == 0) {
            continue;
        }
        line("pin %d %s", pin, config->mode == GPIO_MODE_OUTPUT ? "output" : "input");
        if (config->pull_up_en == GPIO_PULLUP_ENABLE) {
            line(" pull-up");
        }
        if (config->pull_down_en == GPIO_PULLDOWN_ENABLE) {
            line(" pull-down");
        }
        if (config->intr_type == GPIO_INTR_NEGEDGE) {
            line(" falling");
        } else if (config->intr_type == GPIO_INTR_POSEDGE) {
            line(" rising");
        } else if (config->intr_type != GPIO_INTR_DISABLE) {
            stop("a driver asked for an interrupt edge without a name");
        }
        line("\n");
    }
    return ESP_OK;
}

esp_err_t gpio_set_level(gpio_num_t pin, uint32_t level)
{
    line("pin %d %s\n", pin, level != 0 ? "high" : "low");
    return ESP_OK;
}

esp_err_t gpio_reset_pin(gpio_num_t pin)
{
    line("pin %d released\n", pin);
    return ESP_OK;
}

esp_err_t gpio_install_isr_service(int flags)
{
    (void)flags;
    line("interrupt service\n");
    return ESP_OK;
}

esp_err_t gpio_isr_handler_add(gpio_num_t pin, gpio_isr_t handler, void *argument)
{
    (void)handler;
    (void)argument;
    line("pin %d handler\n", pin);
    return ESP_OK;
}

esp_err_t gpio_isr_handler_remove(gpio_num_t pin)
{
    line("pin %d handler removed\n", pin);
    return ESP_OK;
}

esp_err_t gpio_intr_enable(gpio_num_t pin)
{
    line("pin %d interrupt on\n", pin);
    return ESP_OK;
}

esp_err_t gpio_intr_disable(gpio_num_t pin)
{
    line("pin %d interrupt off\n", pin);
    return ESP_OK;
}

esp_err_t i2c_master_bus_add_device(i2c_master_bus_handle_t bus, const i2c_device_config_t *config,
                                    i2c_master_dev_handle_t *device)
{
    (void)bus;
    struct i2c_master_dev_t *added = calloc(1, sizeof(*added));
    if (added == NULL) {
        return ESP_ERR_NO_MEM;
    }
    added->address = config->device_address;
    added->hertz = config->scl_speed_hz;
    line("device %02x %u\n", (unsigned)added->address, (unsigned)added->hertz);
    *device = added;
    return ESP_OK;
}

esp_err_t i2c_master_bus_rm_device(i2c_master_dev_handle_t device)
{
    line("device %02x removed\n", (unsigned)device->address);
    free(device);
    return ESP_OK;
}

esp_err_t i2c_master_multi_buffer_transmit(i2c_master_dev_handle_t device,
                                           i2c_master_transmit_multi_buffer_info_t *buffers, size_t count,
                                           int timeout_ms)
{
    (void)timeout_ms;
    line("write %02x", (unsigned)device->address);
    for (size_t index = 0; index < count; index++) {
        trace_bytes(buffers[index].write_buffer, buffers[index].buffer_size);
    }
    return trace_write_outcome();
}

esp_err_t i2c_master_transmit(i2c_master_dev_handle_t device, const uint8_t *write_buffer, size_t write_size,
                              int timeout_ms)
{
    (void)timeout_ms;
    line("write %02x", (unsigned)device->address);
    trace_bytes(write_buffer, write_size);
    return trace_write_outcome();
}

esp_err_t i2c_master_receive(i2c_master_dev_handle_t device, uint8_t *read_buffer, size_t read_size,
                             int timeout_ms)
{
    (void)timeout_ms;
    line("read %02x %zu", (unsigned)device->address, read_size);
    return trace_read_outcome(read_buffer, read_size);
}

esp_err_t i2c_master_transmit_receive(i2c_master_dev_handle_t device, const uint8_t *write_buffer,
                                      size_t write_size, uint8_t *read_buffer, size_t read_size,
                                      int timeout_ms)
{
    (void)timeout_ms;
    line("write-read %02x", (unsigned)device->address);
    trace_bytes(write_buffer, write_size);
    line(" then %zu", read_size);
    return trace_read_outcome(read_buffer, read_size);
}

static esp_err_t stream_start(esp_lcd_panel_t *panel)
{
    (void)panel;
    line("stream\n");
    return ESP_OK;
}

static esp_err_t stream_stop(esp_lcd_panel_t *panel)
{
    line("stream stopped\n");
    free(panel);
    return ESP_OK;
}

esp_err_t esp_lcd_new_panel_dpi(esp_lcd_dsi_bus_handle_t bus, const esp_lcd_dpi_panel_config_t *panel_config,
                                esp_lcd_panel_handle_t *ret_panel)
{
    (void)bus;
    (void)panel_config;
    esp_lcd_panel_t *panel = calloc(1, sizeof(*panel));
    if (panel == NULL) {
        return ESP_ERR_NO_MEM;
    }
    panel->init = stream_start;
    panel->del = stream_stop;
    *ret_panel = panel;
    return ESP_OK;
}
