---
date: 2026-11-16
---

# Wake the panel when the device moves after a still period

## Status

Accepted.

## Context

The QMI8658 sits on the shared bus, which the bus task owns.
The publisher's example sets the accelerometer to ±8 g, reads six bytes from `35h` every 25 ms, and leaves both interrupt lines unused.
No session has measured the vibration of a desk.

## Decision

The bus task sets up the accelerometer once in each run and reads it every 100 ms between two contact readings.
A reading that differs from a held reference by more than 0.1 g, summed over the axes, counts as motion after five still seconds.
Motion lights the panel alone, and a panel that motion woke from dark takes the next input as its wake.

## Alternatives

A wake interrupt needs registers that no saved source sets.
A setting would change the stored settings record before a session measures the need.

## Consequences

A sensor that reads the desk as motion never wakes the panel, instead of keeping it lit.

## Confirmation

Core tests of the still period and runtime cases of a tilted device.
A session has to show a lift that wakes the panel and typing that doesn't.
