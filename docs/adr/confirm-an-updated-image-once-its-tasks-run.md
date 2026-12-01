---
date: 2026-11-21
---

# Confirm an updated image once its tasks run

## Status

Accepted.

## Context

With [app rollback](https://github.com/espressif/esp-idf/blob/v5.5.6/docs/en/api-reference/system/ota.rst#L36-L45) on, the bootloader [returns](https://github.com/espressif/esp-idf/blob/v5.5.6/docs/en/api-reference/system/ota.rst#L100-L113) to the earlier image when an updated image resets before its confirmation.
An unconfirmed image [refuses](https://github.com/espressif/esp-idf/blob/v5.5.6/components/app_update/esp_ota_ops.c#L164-L172) to open an update.
Without rollback, recovery takes a console write, which replaces every stored setting.

## Decision

The boot settings turn app rollback on.
The program confirms its image once three status statements show growing read counts and a growing wait count, as a core rule judges.
It also confirms before a restart after a profile write and before it opens an update, because the host link carried that request.

## Alternatives

A confirmation at the start of the tasks misses a fault in their first seconds.
A confirmation at the greeting of a host returns a device that a person flipped to the console side.

## Consequences

An image that stops responding with running counts stays.
A reset within 4.5 s of the first start after an update returns to the earlier image.

## Confirmation

Core and probe tests, and the console line `knob image` after an update.
Reconsider once a self-test reads more than the counts.
