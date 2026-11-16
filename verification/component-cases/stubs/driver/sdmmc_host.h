#pragma once

/* The card host driver of the framework that the card component configures, with the fields that it sets. */

#include <stdint.h>

#include "sd_protocol_types.h"

typedef int gpio_num_t;

#define SDMMC_HOST_SLOT_0 0
#define SDMMC_HOST_SLOT_1 1

typedef struct {
    gpio_num_t clk;
    gpio_num_t cmd;
    gpio_num_t d0;
    gpio_num_t d1;
    gpio_num_t d2;
    gpio_num_t d3;
    uint8_t width;
    uint32_t flags;
} sdmmc_slot_config_t;

/* The framework defaults name slot 1 at the default clock, so a component that keeps them fails its cases. */
#define SDMMC_HOST_DEFAULT() {.slot = SDMMC_HOST_SLOT_1, .max_freq_khz = 20000, .pwr_ctrl_handle = 0}

/* The defaults hold no wire of the board and a flag, so a component that keeps one fails its cases. */
#define SDMMC_SLOT_CONFIG_DEFAULT() \
    {.clk = -1, .cmd = -1, .d0 = -1, .d1 = -1, .d2 = -1, .d3 = -1, .width = 0, .flags = 1}
