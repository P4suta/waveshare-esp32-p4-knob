---
date: 2026-11-30
---

# Put a dark panel to sleep

## Status

Proposed.

## Context

Display-off `0x28` blanks the pixels and changes no other status, as section 7.5.19 of the [CO5300 specification](https://files.waveshare.com/wiki/common/Co5300_Datasheet.pdf) states.
Sleep-in `0x10` stops the converter, the oscillator, and the scan, as section 7.5.11 states.
The panel takes 120 ms to leave the sleep and asks for 120 ms between the two sleep commands.

## Decision

A dark scene sends display-off and then sleep-in.
A wake sends sleep-out no sooner than 120 ms after sleep-in, draws its frame, and sends display-on 120 ms after sleep-out.

## Alternatives

Display-off alone wakes at once and keeps the converter running through each dark hour.
A stop of the pixel stream would also spare memory reads, and it would rebuild the display link at each wake.

## Consequences

A wake shows its frame about 120 ms later.

## Confirmation

Runtime cases check the commands and the waits.
Reconsider when a device shows a blank or late frame after a wake, or a current measurement finds no saving.
