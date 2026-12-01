---
date: 2026-11-20
---

# Show a host dial in place of the layer view and send its detents to the host

## Status

Accepted.

## Context

A script on a Mac needs the knob for its own value without a profile write.
The core decides every input.

## Decision

A host shows a dial: a label under the rule of a profile name, two bounds of 16 bits, and a value between them.
The dial replaces the layer view alone, so other screens stay on top.
A detent moves the value by one and reaches the host, and a detent at a bound keeps the value and ticks nothing, as a [slider](https://www.w3.org/WAI/ARIA/apg/patterns/slider/) stops at its range.
A tap or the `BOOT` key sends a press, and the `PWR` key or a departure of the program closes the dial.

## Alternatives

Host actions in a profile need a write for each change.
Detents without bounds leave the shown value to the host.

## Consequences

The ring menu waits for the close of a dial, and a drop of the report link leaves the dial.

## Confirmation

Core tests, runtime cases, and a session that runs `knobctl dial` with a device.
Reconsider when the knob gains a press.
