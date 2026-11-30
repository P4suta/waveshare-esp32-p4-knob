#pragma once

#include <stdint.h>

typedef uint32_t TickType_t;
typedef int BaseType_t;
typedef unsigned int UBaseType_t;

#define pdFALSE 0
#define pdTRUE 1
#define pdPASS pdTRUE

/* The host cases count one tick for each millisecond. */
#define pdMS_TO_TICKS(milliseconds) ((TickType_t)(milliseconds))
