---
date: 2026-11-20
---

# Add host link kinds under format 1 until a release

## Status

Proposed.

## Context

Each host link message opens with a format byte, and the decoder refuses another format and an unknown kind.
The credentials kinds `0x07`, `0x08`, `0x86`, and `0x87` joined the first eleven kinds, and no device or host has used the link yet.

## Decision

A new kind takes the next free code on its side and keeps format 1, as long as every earlier kind keeps its layout.
A change to the layout of an earlier kind takes format 2.

## Alternatives

A new format for each new kind would make an earlier decoder refuse every message instead of the new kinds alone.

## Consequences

An earlier decoder refuses a new kind as unknown and answers nothing that it can't read.
The first released firmware or `knobctl` ends this rule, because a host and a device can then hold different kinds.

## Confirmation

The message tests pin the code and the layout of each kind, and the first release reopens this record.
