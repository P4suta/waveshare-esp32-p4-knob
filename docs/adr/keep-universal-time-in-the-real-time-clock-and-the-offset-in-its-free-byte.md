---
date: 2026-11-16
---

# Keep universal time in the real-time clock and the offset in its free byte

## Status

Accepted.

## Context

The device restarts after each profile write, and a host gives the time only after a greeting.
The PCF85063 counts through a restart, and both of its variants hold a free RAM byte at register `03h`.

## Decision

The real-time clock keeps universal time, and its RAM byte keeps the local offset in quarter hours.
The task that owns the bus reads registers `03h` to `0Ah` at its start and writes them in one access after each host time.
A stopped oscillator, an unreadable answer, or a field outside its range leaves the clock unset.
The same task reads the contacts, so the bus has one owner.

## Alternatives

The settings record could keep the offset, which would change its format and write the flash at each change of the offset.
A local time in the chip would lose the offset at a change of daylight time.

## Consequences

The calendar of the chip ends in 2099.

## Confirmation

Codec tests of every day, and runtime cases of a restart.
A device session has to show the oscillator flag clear after a write.
