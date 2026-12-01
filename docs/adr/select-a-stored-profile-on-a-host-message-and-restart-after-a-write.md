---
date: 2026-11-16
---

# Select a stored profile on a host message and restart after a write

## Status

Accepted.

## Context

A host switches the profile with the frontmost app and writes edited profiles.
The tasks borrow one profile, a record holds 1,976 bytes, and their future has 1,656 bytes left.
The lints forbid `RefCell` and `Mutex`.

## Decision

The board loads four stored profiles before the tasks start, and the tasks share them read only.
A host message selects a slot without a write, and the core lets go of every key first.
A written profile passes the profile decoder, reaches the store, and restarts the device.
Frames use consistent overhead byte stuffing and a 32-bit check, their first byte names the link format, and the board lends the buffers.
Host actions travel as numbers that the host maps to commands.

## Alternatives

Swapping one profile in place needs shared mutable state or room in the future.
A write at each app change wears the storage partition.

## Consequences

A write drops the link until the device returns.

## Confirmation

Codec, core, and runtime tests cover selections and writes.
Reconsider when a write must keep the device running.
