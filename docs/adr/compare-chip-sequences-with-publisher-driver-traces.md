---
date: 2026-11-16
---

# Compare chip sequences with publisher driver traces

## Status

Proposed.

## Context

The panel and the capacitive controller need exact command sequences, and the catalog holds no datasheet.
The publisher's C drivers state those sequences, and the device hasn't arrived.
The firmware drives both chips through Rust ports.

## Decision

Hold each chip's sequences as plain steps in a portable crate.
Compile the preserved drivers on the host with recording stubs and the framework's own bus framing.
Commit the traces, and compare every step with them in tests.
Regenerate the traces in the fast gate.

## Alternatives

Transcribing the sequences from the source would leave each value to review.
Linking the C drivers into the firmware would move display and input out of the tested Rust path.
A bus capture needs the delivered unit.

## Consequences

The fast gate needs a C compiler.
A trace proves agreement with the publisher's source and nothing about the chips.

## Confirmation

The gate fails on a drifted trace, and the codec tests fail on a changed step.
Reconsider when a device session contradicts a traced sequence.
