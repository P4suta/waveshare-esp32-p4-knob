---
date: 2026-11-20
---

# Lead the stream clocks with the input channel of a pair

## Status

Proposed.
Once accepted, it replaces the [one-way stream record](lead-the-stream-clocks-with-a-one-way-output-channel.md).

## Context

The input codec puts both microphones on the data in wire of the same stream.
Both codecs follow one bit clock, one word select, and one master clock.
The framework makes the second channel of a pair follow the first and binds the master clock to the leader.
The vendored hardware layer sets up the input channel first.

## Decision

The firmware builds the stream as a pair and starts the input channel and then the output channel with the board.
Both channels run until the program ends, and the framework drops the oldest unread input buffer.

## Alternatives

A patched hardware layer could set up the output channel first and let it lead.
The one-way output stream leaves the microphones without a channel.

## Consequences

The playback codec depends on the input channel for its clocks.
The input channel fills its ring while no task reads it.

## Confirmation

The emulator probe rejects a stream without both channels.
Reconsider when a device session shows no clocks or a pop at the start of either channel.
