#pragma once

#include <stdbool.h>
#include <stdint.h>

#include "esp_err.h"

#ifdef __cplusplus
extern "C" {
#endif

/* Creates the guard, which checks the system timer counters every 500 microseconds while it runs. */
esp_err_t knob_guard_init(void);

/* Starts the guard at once and cancels a pending stop, and reports whether the guard runs. */
bool knob_guard_hold(void);

/* Stops the guard 200 ms from now, unless a hold comes first. */
void knob_guard_release(void);

/* Counts the times that the guard put a counter back since the start. */
uint32_t knob_guard_repairs(void);

#ifdef __cplusplus
}
#endif
