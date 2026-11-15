#pragma once

#include "freertos/FreeRTOS.h"

/* The recorder writes each wait that lasts one tick or more. */
void vTaskDelay(TickType_t ticks);
