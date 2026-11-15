---
date: 2026-11-16
---

# Reach every screen with the knob and the two side keys

## Status

Proposed.

## Context

The built-in profile fills all eight layers and the whole ring menu.
The soft keys and the settings need a place and a route.
The [interaction reference](../../.agents/skills/waveshare-esp32-p4-knob/references/interaction.md) gives every path gesture a second route.

## Decision

The `BOOT` key opens the ring menu of the layers and chooses the highlighted entry of any other screen.
The `PWR` key opens the system list and goes back from any other screen.
The knob moves the highlight on every screen but the layer view.
The system list holds the soft keys and the settings.
A profile keeps its soft-key pages beside its layers, so a page takes no layer.
`LongPress` opens the ring menu too.

## Alternatives

A ninth stop in the ring would mix layers with system screens.
Soft-key pages as layers would take the place of presets.

## Consequences

The side keys stop moving one layer on and back, and the ring menu replaces that route.
Each screen needs a highlight that the knob moves.

## Confirmation

Core tests reach every screen with the keys and knob steps alone.
Reconsider after a device session with the menu.
