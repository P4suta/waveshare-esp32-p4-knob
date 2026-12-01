---
date: 2026-11-16
---

# Group the system list into settings, tools, and the device

## Status

Accepted.

## Context

The project keeps each list at five rows or fewer, because the [listbox pattern](https://www.w3.org/WAI/ARIA/apg/patterns/listbox/) recommends keys for both ends past five options and the device has none.
The system list reached five rows with the battery, and the diagnostics pages, the sound, the card, and the wireless hosts need rows.
The full tool list then needed a row for the gauges of a host.

## Decision

The system list holds the key row, then `Settings`, `Tools`, and `Device`.
`Settings` holds the [display group](group-the-display-settings-under-one-row-of-the-system-list.md) and the other settings.
`Tools` holds `Clock`, a `Timers` group of the tools that run and pause, `Alarm`, and `Gauges`.
`Device` holds the battery and each later page about the device.

## Alternatives

A flat list of `Display`, `Feedback`, `Tools`, and `Device` keeps the display one level higher and leaves the system list full.

## Consequences

A display setting and each timer take one more key press to reach.
The system list and the tool list keep a free row.

## Confirmation

Core tests of each way in and out of the lists, and a look at each list on a device.
