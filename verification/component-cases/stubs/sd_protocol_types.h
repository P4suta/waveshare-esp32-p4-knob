#pragma once

/* The card types of the framework that the card component reads, with the fields that it uses. */

#include "sd_pwr_ctrl_by_on_chip_ldo.h"

#define SDMMC_FREQ_HIGHSPEED 40000

typedef struct {
    int slot;
    int max_freq_khz;
    sd_pwr_ctrl_handle_t pwr_ctrl_handle;
} sdmmc_host_t;

typedef struct {
    int capacity;
    int sector_size;
} sdmmc_csd_t;

typedef struct {
    sdmmc_csd_t csd;
} sdmmc_card_t;
