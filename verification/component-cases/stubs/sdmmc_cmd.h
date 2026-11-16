#pragma once

/* The card protocol of the framework that the card component asks whether a mounted card still answers. */

#include "esp_err.h"
#include "sd_protocol_types.h"

esp_err_t sdmmc_get_status(sdmmc_card_t *card);
