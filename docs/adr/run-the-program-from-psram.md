---
date: 2026-12-01
---

# Run the program from PSRAM

## Status

Accepted.

## Context

The pixel stream reads its frame from PSRAM.
While code runs from flash, each flash write suspends the external memory cache, as `spi_flash_os_func_app.c` of framework 5.5.6 shows.
The panel flashed blue during each update.

## Decision

The firmware sets `CONFIG_SPIRAM_XIP_FROM_PSRAM`, so code and read-only data run from PSRAM and a flash write keeps the cache on.
The firmware gate refuses a device build without it.
The emulator models no PSRAM, so its probe runs from flash.

## Alternatives

A frame in internal RAM would take 434,312 bytes of the 768 KB that the chip data sheet names.
Automatic flash suspension depends on an unnamed flash part.
The status quo keeps the flashes.

## Consequences

About 3.9 MB of PSRAM leaves the heap, each start copies it, and instruction fetches share the bus with the pixel stream.

## Confirmation

The device record shows paced copies flashing from flash and not from PSRAM.
Reconsider when the panel underruns under load or the PSRAM heap runs short.
