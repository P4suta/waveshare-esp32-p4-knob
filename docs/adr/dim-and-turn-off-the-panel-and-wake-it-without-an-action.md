---
date: 2026-11-16
---

# Dim and turn off the panel and wake it without an action

## Status

Proposed.

## Context

A still frame wears the pixels of the organic light-emitting panel.
The settings hold a time to dim and a time to turn off, and a dark panel hides every target.

## Decision

The core decides the light from the time since the last input.
After the time to dim, the panel shows a quarter of the kept brightness.
After the time to turn off, display-off and then [sleep-in](put-a-dark-panel-to-sleep.md) turn the panel dark.
An input on a dimmed panel acts as usual.
The input that wakes a dark panel does nothing else, and a waking finger does nothing until it lifts.
An end of a tool lights the panel, and a host message never does.

## Alternatives

A waking knob step that also acts would change the volume behind a dark panel.
A brightness of zero would keep the panel driving its pixels.

## Consequences

A dark panel swallows one step, key, or tap.

## Confirmation

Core tests and one runtime case of the commands.
A device has to take both commands over the display link.
Reconsider when the motion sensor wakes the panel.
