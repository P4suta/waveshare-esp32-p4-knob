#pragma once

#include <stdlib.h>

#define MALLOC_CAP_DEFAULT 0

static inline void *heap_caps_calloc(size_t count, size_t size, unsigned capabilities)
{
    (void)capabilities;
    return calloc(count, size);
}
