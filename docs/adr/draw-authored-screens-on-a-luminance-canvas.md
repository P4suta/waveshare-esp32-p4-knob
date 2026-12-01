---
date: 2026-11-16
---

# Draw authored screens on a luminance canvas

## Status

Accepted.

## Context

The interface policy restricts authored screens to black and white and accepts anti-aliased edges.
The round 466 × 466 panel takes RGB565 pixels.
The device shows no photographs and mirrors no host content.

## Decision

Draw every screen into an 8-bit luminance canvas of 466 × 466 bytes.
Expand the canvas to RGB565 through a 256-entry table when presenting a frame.
Compute edge coverage for discs, rings, arcs, capsules, and rounded rectangles in integer fixed point.
Generate character and icon coverage tables from pinned source files with redistribution licenses.

## Alternatives

An RGB565 canvas would let drawing code emit color, so the monochrome rule would depend on review.
A 1-bit canvas would leave curved edges jagged.
`LVGL` is a C library, which would move drawing out of the tested Rust path.
The [Slint license](https://github.com/slint-ui/slint/blob/master/LICENSE.md) excludes embedded systems from its royalty-free terms.

## Consequences

The canvas uses 217,156 bytes, and the expansion visits every pixel of a presented frame.
A color surface would need a second drawing target and a new decision.

## Confirmation

Rendering tests require black pixels outside radius 233 and compare frame digests.
Reconsider when a screen needs color content.
