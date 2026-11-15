---
date: 2026-11-16
---

# Decode knob steps from timestamped switch samples

## Status

Proposed.

## Context

The [hardware reference](../../.agents/skills/waveshare-esp32-p4-knob/references/hardware.md) describes two direction switches that pulse once per detent.
The publisher measured closures of 5 ms or more, detents at least 12 ms apart, and bounce under 1 ms.
The vibration motor can make the system timer jump backward.

## Decision

The adapter timestamps both switch levels in microseconds.
A pure core decoder accepts a level after it holds for 2 ms and emits one step per accepted closure.
It rejects a step within 12 ms of the previous one and a closure while the other switch holds closed.
Elapsed time sums forward differences between samples, and one pair of samples adds at most 1 ms to a hold.

## Alternatives

A pulse counter would count bounce as steps.
Decoding in the adapter would leave the rule outside host tests.
A quadrature decoder doesn't fit independent switches.

## Consequences

The adapter samples every 500 µs while a level settles.
The decoder drops and counts detents faster than one per 12 ms.

## Confirmation

Tests check that bounce emits nothing, one closure emits one step, and no clock fault adds a step.
Reconsider the durations after measuring the knob.
