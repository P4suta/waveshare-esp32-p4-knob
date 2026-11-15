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

The adapter captures both switch levels with a microsecond timestamp.
A pure core debouncer accepts a closure after 2 ms and emits one step.
It rejects a second step within 12 ms and restarts its timing when a timestamp moves backward.
Board constants hold both durations.

## Alternatives

A pulse counter counts edges, so bounce would add steps.
Decoding in the adapter, as the publisher does, would leave the rule outside host tests and bounded proofs.
A quadrature decoder doesn't apply to independent switches.

## Consequences

Wake latency can't change the result.
The adapter runs a sampling timer while the knob moves.
The debouncer drops and counts detents faster than one per 12 ms.

## Confirmation

Tests and bounded proofs check that a short pulse emits nothing, one closure emits one step, and a backward timestamp adds none.
Reconsider the durations after measuring the delivered knob.
