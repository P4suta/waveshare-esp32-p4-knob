---
date: 2026-11-16
---

# Name the view of the panel in the core

## Status

Proposed.

## Context

The core names the active layer, and the display task derives the icon and the frame from it.
A menu, a key grid, and a settings list need more than a layer number.
A screen rule in the runtime would escape the core's tests.

## Decision

The core names one view after each transition and states the view when it changes.
A view holds what the screen needs beside the profile and the settings.
The display task draws the view and decides nothing else.
A layer holds its icon, and a stored profile keeps the icon as a code that no new icon renumbers.

## Alternatives

Deriving each screen in the display task would split the screen rules over two crates.
Drawing in the core would tie the core to pixels.

## Consequences

Each new screen adds a view and a drawing.
The view travels through the runtime by value, so its size counts toward the bound of the tasks.

## Confirmation

Core tests name the view after each transition, and end-to-end cases compare its frame.
Reconsider when a screen needs state that the core can't hold.
