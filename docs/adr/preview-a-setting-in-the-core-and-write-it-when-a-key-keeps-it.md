---
date: 2026-11-16
---

# Preview a setting in the core and write it when a key keeps it

## Status

Accepted.

## Context

The settings load once, and no input changes them.
A person has to see a brightness and feel a strength before choosing one.
A flash store wears with each write.

## Decision

The core holds the kept settings and one highlighted value.
The highlight previews a brightness and a strength.
The `BOOT` key keeps that value, and the `PWR` key restores the kept one.
The W3C [grid pattern](https://www.w3.org/WAI/ARIA/apg/patterns/grid/) undoes an edit on Escape likewise.
The runtime writes kept settings that differ from the stored record.

## Alternatives

Applying and writing each step needs no second key, but it wears the store and leaves no way back.
Settings in the runtime would split one decision between the core and the tasks.

## Consequences

A rotation shows after a keep, so the screen never turns under the knob.
A failed write holds until the restart.

## Confirmation

Core tests reject a preview that outlives the `PWR` key and a write without a keep.
Reconsider when a host changes a setting over the link.
