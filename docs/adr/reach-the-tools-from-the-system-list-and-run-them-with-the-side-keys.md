---
date: 2026-11-16
---

# Reach the tools from the system list and run them with the side keys

## Status

Accepted.

## Context

The device needs tools that work without a host.
Every screen has to answer the knob and the two side keys, because the knob has no press.

## Decision

A tools row of the system list opens a list of the four tools.
On a tool, the boot key starts or pauses it, and the power key returns to the list.
A knob step sets a paused countdown in minutes, resets a paused stopwatch, and skips a paused focus phase.
Tools run on every screen.
An end takes the view over any screen and asks the motor for a signal whatever the vibration setting.
The next input ends the showing and does nothing else.

## Alternatives

Tool layers in a profile would vanish with a profile that lacks them.
An end shown on its tool alone would pass unseen under another screen.

## Consequences

The system list grows to five rows, and the motor plays a signal.

## Confirmation

Core tests and runtime cases of an ended countdown and a host time.
Reconsider when the knob gains a press or a speaker plays the signal.
