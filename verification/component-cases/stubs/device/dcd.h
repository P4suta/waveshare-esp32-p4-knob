#pragma once

/* The event numbers follow TinyUSB 0.21, whose interrupt handler hands them to the event hook of the component. */
typedef enum { DCD_EVENT_INVALID = 0, DCD_EVENT_BUS_RESET = 1 } dcd_eventid_t;
