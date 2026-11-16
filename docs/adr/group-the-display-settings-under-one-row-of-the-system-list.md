---
date: 2026-11-16
---

# Group the display settings under one row of the system list

## Status

Proposed.

## Context

A person needs to change the time to dim and the time to turn off.
The system list holds five rows, and the listbox pattern strongly recommends keys for both ends of a longer list.
The knob and the two side keys have no such keys.

## Decision

A display row takes the places of the brightness and the rotation rows.
It opens a list of the brightness, the time to dim, the time to turn off, and the rotation.
The time to dim offers never and 10 to 45 seconds, and the time to turn off offers never and 1 to 10 minutes, so every pair stays valid.
The values of a display setting return to the display list.

## Alternatives

A flat list of seven rows would need a gesture for both ends.
A wrap would drop the silent stop that a hand feels at an end.

## Consequences

The brightness and the rotation take one more key press.

## Confirmation

Core tests of each list and value, and drawing tests of both lists.
Reconsider when a list needs more than five rows.
