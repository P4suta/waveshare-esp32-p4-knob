#pragma once

#include <stdbool.h>
#include <stdint.h>

typedef struct {
    uint32_t h_size;
    uint32_t v_size;
    uint32_t hsync_pulse_width;
    uint32_t hsync_back_porch;
    uint32_t hsync_front_porch;
    uint32_t vsync_pulse_width;
    uint32_t vsync_back_porch;
    uint32_t vsync_front_porch;
} esp_lcd_video_timing_t;

typedef struct esp_lcd_panel_io_t *esp_lcd_panel_io_handle_t;
typedef struct esp_lcd_panel_t *esp_lcd_panel_handle_t;

typedef enum {
    LCD_RGB_ELEMENT_ORDER_RGB,
    LCD_RGB_ELEMENT_ORDER_BGR,
} lcd_rgb_element_order_t;

typedef lcd_rgb_element_order_t lcd_color_rgb_endian_t;
typedef lcd_rgb_element_order_t esp_lcd_color_space_t;

typedef enum {
    LCD_RGB_DATA_ENDIAN_BIG,
    LCD_RGB_DATA_ENDIAN_LITTLE,
} lcd_rgb_data_endian_t;

typedef struct {
    int unused;
} esp_lcd_panel_io_event_data_t;

typedef bool (*esp_lcd_panel_io_color_trans_done_cb_t)(esp_lcd_panel_io_handle_t panel_io,
                                                       esp_lcd_panel_io_event_data_t *edata, void *user_ctx);

typedef struct {
    esp_lcd_panel_io_color_trans_done_cb_t on_color_trans_done;
} esp_lcd_panel_io_callbacks_t;
