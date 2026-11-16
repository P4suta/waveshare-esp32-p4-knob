---
date: 2026-11-16
---

# Turn the content and the contacts by one kept rotation

## Status

Proposed.

## Context

A person mounts the round device at any angle, and the settings hold quarter turns.
The W3C [orientation criterion](https://www.w3.org/TR/WCAG22/#orientation) asks that content works in more than one display orientation.
The drawn content, the hit tests, and the finger paths have to turn together.

## Decision

Every screen and layout keeps one upright space.
The core turns each contact into that space before the recognizer takes it.
The display turns each frame out of that space while it copies the pixels to the panel.
One function pair of the core holds both mappings.

## Alternatives

A panel command would cost no copy, but the publisher's [driver](../../.agents/skills/waveshare-esp32-p4-knob/references/upstream/esp_lcd_co5300/esp_lcd_co5300_spi.c) reports that the panel exchanges no axes.
A rotation inside each screen would repeat the mapping in every layout.

## Consequences

Each frame costs one mapping per pixel.
A contact across a kept rotation completes nothing.

## Confirmation

One test pins a content pixel to its panel pixel, and the cases compare turned frames, taps, and paths.
Reconsider when a device session shows the cost of the copy.
