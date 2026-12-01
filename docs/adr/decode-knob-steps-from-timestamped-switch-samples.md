---
date: 2026-11-16
---

# Decode knob steps from timestamped switch samples

## Status

Accepted.

## Context

The [hardware reference](../../.agents/skills/waveshare-esp32-p4-knob/references/hardware.md) describes two switches that pulse once per detent.
The publisher measured closures of 5 ms or more, detents 12 ms apart or more, and bounce under 1 ms.
The vibration motor can make the system timer jump backward.

## Decision

The adapter timestamps both switch levels in microseconds.
A core decoder accepts a level held for 2 ms and emits one step per accepted closure.
It rejects a step within 12 ms of the last one and a closure while the other switch holds closed.
Elapsed time sums forward differences, and one sample pair adds at most 1 ms to a hold.
After a level change, the adapter takes 26 more samples at 500 µs, which prove the spacing before a pause.

## Alternatives

A pulse counter would count bounce as steps.
Adapter decoding would escape host tests.
Assuming a pause at each backward timestamp would admit early steps.

## Consequences

The decoder drops detents faster than one per 12 ms.

## Confirmation

Tests check that bounce emits nothing, each closure steps once, and a backward timestamp adds or loses no step.
Reconsider the durations after measuring the knob.
