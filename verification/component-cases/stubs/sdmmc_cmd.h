#pragma once

/* The card protocol of the framework that the card component and the coprocessor component call. */

#include <stdint.h>

#include "esp_err.h"
#include "freertos/FreeRTOS.h"
#include "sd_protocol_types.h"

esp_err_t sdmmc_get_status(sdmmc_card_t *card);
esp_err_t sdmmc_io_read_byte(sdmmc_card_t *card, uint32_t function, uint32_t reg, uint8_t *out_byte);
esp_err_t sdmmc_io_write_byte(sdmmc_card_t *card, uint32_t function, uint32_t reg, uint8_t in_byte,
                              uint8_t *out_byte);
esp_err_t sdmmc_io_wait_int(sdmmc_card_t *card, TickType_t timeout_ticks);
