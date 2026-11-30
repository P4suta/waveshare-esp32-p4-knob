#pragma once

#include <stdbool.h>
#include <stdint.h>

/* The interface that TinyUSB 0.21 gives its class drivers, of which the component releases the claim of an endpoint. */
bool usbd_edpt_release(uint8_t rhport, uint8_t ep_addr);
