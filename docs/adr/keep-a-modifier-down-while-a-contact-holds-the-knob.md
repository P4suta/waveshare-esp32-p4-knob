---
date: 2026-11-16
---

# Keep a modifier down while a contact holds the knob

## Status

Accepted.

## Context

One Command-Tab stroke for each knob step alternates between two apps.
Apple's [window page](https://support.apple.com/guide/mac-help/work-with-app-windows-mchlp2469/mac) holds Command, presses Tab, moves with arrow keys, and chooses by releasing Command.
The pump releases every key after each press.

## Decision

An action names modifiers, an opening key, and a moving key.
A layer binds it to steps under a modifier contact alone.
The pump keeps those modifiers down between the strokes of a hold.
The hold ends with the contact, a change of screen or layer, a lost link, or another stroke.
Its release follows every waiting stroke.

## Alternatives

A keyboard firmware [macro page](https://github.com/qmk/qmk_firmware/blob/6facb7a079740f975c41c9ae8d95f0735097933e/docs/feature_macros.md) releases Alt after 1000 ms without a tap.
That needs one hand, but it sets a time limit and switches unasked.
One stroke for each step stays stateless and reaches two apps.

## Consequences

The desktop chords leave the knob for soft keys.
Command-Left reaches the front app when the host shows no switcher.

## Confirmation

Core tests model the host's modifiers and reject one that outlives its contact.
Reconsider after a device session with the switcher.
