---
date: 2026-11-16
---

# Group the system list into settings, tools, and the device

## Status

Proposed.

## Context

The project keeps each list at five rows or fewer, because the [listbox pattern](https://www.w3.org/WAI/ARIA/apg/patterns/listbox/) recommends keys for both ends past five options and the device has none.
The system list reached five rows with the battery, and the diagnostics pages, the sound, the card, and the wireless hosts need rows.

## Decision

The system list holds the key row, then `Settings`, `Tools`, and `Device`.
`Settings` holds the [display group](group-the-display-settings-under-one-row-of-the-system-list.md) and the other settings.
`Device` holds the battery and each later page about the device.

## Alternatives

A flat list of `Display`, `Feedback`, `Tools`, and `Device` keeps the display one level higher and leaves the system list full.

## Consequences

A display setting takes one more key press to reach.
The system list keeps a free row.

## Confirmation

Core tests of each way in and out of the three lists, and a look at each list on a device.
