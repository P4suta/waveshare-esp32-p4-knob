---
date: 2026-11-16
---

# Shift the whole frame by up to 2 px once a minute

## Status

Proposed.

## Context

An AMOLED pixel wears with its light, and the setting `Never` keeps a still view lit for hours.
The [Wear OS guide](https://developer.android.com/training/wearables/views/always-on) states that the system shifts the content of a display that needs burn-in protection, and it names no amplitude or period.

## Decision

As a project judgment, the core steps an offset once a minute around a closed path through the 25 points within 2 px of the middle.
Each step moves each axis by 1 px at most.
It counts the minutes on its forward time, so a clock that steps back replays no offset.
The display task copies the canvas at that offset in panel space, and pixels past the round edge stay black.

## Alternatives

A shift of each screen element would spread one rule over every screen.

## Consequences

A shift spreads thin strokes, while the filled chosen row and the rim wear as before.
Each start begins at the middle point, and a hit test ignores the 2 px.

## Confirmation

Core tests of the path and runtime cases of a still view that shifts after a minute.
