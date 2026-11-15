---
date: 2026-11-16
---

# Simulate the device with the production tasks on a host board

## Status

Proposed.

## Context

The device hasn't arrived, and the [port decision](execute-firmware-tasks-through-peripheral-ports.md) lets the production tasks run on host ports.
The runtime tests hold the one host board in a test crate.
A simulator has to show frames and take input before a device session can.

## Decision

`device-preview` owns the host board and runs the production `run` on it under a virtual clock.
The runtime tests and the simulator share that board.
An event script drives the ports, and a replay reads no wall clock.
`native-preview` adds the window and the exports.

## Alternatives

Driving the core without the tasks would repeat the display, link, and motor rules in the simulator.
A second set of fakes would let the simulator and the tests disagree about a peripheral.

## Consequences

The runtime tests depend on the preview library through a development dependency.
The simulator shows what the tasks ask of the ports and nothing about the chips.

## Confirmation

Tests compare the frame digest and the report log of each fixture, and two replays of one script.
Reconsider when a device session shows a difference that the host board hides.
