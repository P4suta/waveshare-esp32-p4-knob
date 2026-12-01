---
date: 2026-11-17
---

# Give the main stack 64 KiB and keep the task future at an eighth

## Status

Accepted.

## Context

The task future takes 4,696 bytes on the host, 424 under its bound, an eighth of the 40 KiB main stack.
Its shared state takes 832 bytes, and the card, audio, Bluetooth, and network ports each add a task.
No session has measured how deep the synchronous calls under the future reach.

## Decision

The main stack takes 64 KiB, and the bound stays an eighth, now 8 KiB.
One thread still polls every task, as host tests do in virtual time.
The status statements of the device program report the fewest free bytes of the main stack.

## Alternatives

Threads for some tasks would end that single executor.
A static shared state saves 832 bytes and needs locking channels or a cell that lends it once.
A quarter of 40 KiB costs no memory and rests on the unmeasured depth.

## Consequences

The stack takes 24 KiB more of the 531 KiB that the emulated boot lists for allocation.

## Confirmation

The bound test, emulator probe, and stack setting check enforce the 8 KiB bound.
Reconsider once a device reports those free bytes.
