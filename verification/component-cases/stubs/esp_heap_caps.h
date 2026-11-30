#pragma once

#include <stddef.h>
#include <stdint.h>

/* The capabilities of the framework allocator, which the host cases ignore. */
#define MALLOC_CAP_DMA (1u << 3)
#define MALLOC_CAP_INTERNAL (1u << 11)

/* The case program defines the allocator, so it can count the buffers of a component. */
void *heap_caps_malloc(size_t size, uint32_t caps);
