---
date: 2026-11-16
---

# Execute firmware tasks through peripheral ports

## Status

Accepted.

## Context

Portable tests and compilation leave firmware task composition unexecuted.
The device hasn't arrived, so no test can run on the board.
The earlier terminal project found target emulation insufficient and ran its production tasks through ports.

## Decision

Put the production Embassy futures in `device-runtime` behind peripheral ports.
The firmware entry point and the host tests call the same tasks.
Time is a port too, so each host test owns a clock and models delays, faults, and cleanup.
A registry names each peripheral's port, fake, simulator input, diagnostics page, settings page, and end-to-end case.
A gate rejects a missing entry.

## Alternatives

A separate host scheduler would leave the production composition untested.
App logic that calls framework drivers directly would run on the device alone.

## Consequences

Adapters stay thin, and a source binding gate and target compilation cover them.
Compiler, framework, and hardware contracts remain trusted.
Electrical behavior requires measurements.

## Confirmation

End-to-end task tests run boot, input, display, persistence, and shutdown through the fake board.
Reconsider emulation when it models the board's peripherals.
