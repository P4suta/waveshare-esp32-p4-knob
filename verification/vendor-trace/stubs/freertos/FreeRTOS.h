#pragma once

#include <stdint.h>

typedef uint32_t TickType_t;
typedef int BaseType_t;

#define pdFALSE 0
#define pdTRUE 1

/*
 * One tick is one millisecond here, so the trace holds the milliseconds that a driver asks for.
 * The device rounds a wait down to whole ticks, and its default tick lasts 10 ms.
 */
#define pdMS_TO_TICKS(milliseconds) ((TickType_t)(milliseconds))

typedef struct {
    uint32_t owner;
    uint32_t count;
} portMUX_TYPE;

#define portMUX_FREE_VAL 0xB33FFFFF
#define portENTER_CRITICAL(lock) ((void)(lock))
#define portEXIT_CRITICAL(lock) ((void)(lock))
