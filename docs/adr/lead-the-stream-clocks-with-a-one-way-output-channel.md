---
date: 2026-11-20
---

# Lead the stream clocks with a one-way output channel

## Status

Superseded by the [paired record](lead-the-stream-clocks-with-the-input-channel-of-a-pair.md).

## Context

The playback codec needs the stream clocks for each of its steps.
The publisher defines one two-way stream for the speaker and the microphone.
The framework makes the second channel of a pair follow the first, and the vendored hardware layer sets up the input first.
No source read so far states whether a follower plays before its leader starts.

## Decision

The firmware builds a one-way output stream, starts its channel with the board, and never stops it.
The output channel leads the clocks, and the driver plays silence without samples.
A stream that fails to start leaves the program running without sound.

## Alternatives

The publisher's pair would bind the data in wire now and rest the clocks on an unread start path.
Clocks that run during a sound alone would delay each tick.

## Consequences

The microphone work has to rebuild the stream as a pair and settle that question.
The clocks run while the sound setting is off.

## Confirmation

The emulator probe rejects a stream that never started.
Reconsider when the microphone work begins or a device session shows no clocks.
