#pragma once

#include "esp_err.h"

/* The host cases judge the returned codes, so these macros drop the log line of the framework. */
#define ESP_RETURN_ON_FALSE(condition, code, tag, ...) \
    do {                                               \
        (void)(tag);                                   \
        if (!(condition)) {                            \
            return (code);                             \
        }                                              \
    } while (0)

#define ESP_RETURN_ON_ERROR(expression, tag, ...) \
    do {                                          \
        (void)(tag);                              \
        esp_err_t returned = (expression);        \
        if (returned != ESP_OK) {                 \
            return returned;                      \
        }                                         \
    } while (0)
