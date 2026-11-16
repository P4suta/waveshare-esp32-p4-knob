---
date: 2026-11-17
---

# Send relative control changes in three encodings and notes as pairs

## Status

Proposed.

## Context

The plan offers Musical Instrument Digital Interface (MIDI) actions with relative control changes, and hosts read a relative value in several conventions.
A note-on without its note-off leaves a note sounding.

## Decision

A relative control change carries the signed stroke count of a knob step in two's complement, binary offset, or a signed bit, clamped to 63, and sends nothing for zero.
Each layer names one channel, and a note sends its note-on and note-off in one transition, which the runtime queues together or drops together.
The core gives USB-MIDI event packets on cable 0, as [the class definition](https://www.usb.org/sites/default/files/midi10.pdf) lays them out in section 4.

## Alternatives

An absolute control change would need a value that the device keeps for each controller.

## Consequences

A host has to select the matching relative mode, and no session has matched these encodings with the mode names of a host.

## Confirmation

Core tests of every count of every encoding and of the packet of each message.
