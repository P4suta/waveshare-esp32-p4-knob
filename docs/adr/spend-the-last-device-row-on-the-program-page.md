---
date: 2026-11-20
---

# Spend the last device row on the program page

## Status

Proposed.

## Context

Each list holds five rows or fewer, as the [grouping record](group-the-system-list-into-settings-tools-and-the-device.md) states.
The diagnostics list holds five pages, the device list four rows, and the system list four rows with a key row.
The start and the counters of the program show on the console alone, which the USB orientation hides.

## Decision

The fifth row of the device list opens the program page, one sheet of five lines.
The free row of the system list opens the wireless group of `Bluetooth`, `Wi-Fi`, `Broker`, and `Update`.
`Bluetooth` opens the three host slots and the pairing.

## Alternatives

One row for the audio and microphones pages frees a device row and costs each page a press.
Spreading the facts over other pages leaves the guard, the sampler, and the stack without one.
The console alone keeps the facts from a device in use.

## Consequences

A later page about the device needs a group of its own, and the system list fills with the wireless group.

## Confirmation

The core test of the device list, the program page cases, and a look at the page on a device.
