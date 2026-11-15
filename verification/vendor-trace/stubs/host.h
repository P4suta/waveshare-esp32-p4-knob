#pragma once

#include <stddef.h>
#include <stdint.h>
#include <sys/cdefs.h>

/* The C library of the device defines this macro, and some host libraries don't. */
#ifndef __containerof
#define __containerof(pointer, type, member) ((type *)((char *)(pointer) - offsetof(type, member)))
#endif
