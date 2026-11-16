---
date: 2026-11-16
---

# Read the battery between contact readings and show it on its own view

## Status

Proposed.

## Context

The device runs from a battery behind an AXP2101 on the shared bus, which the bus task owns.
The publisher's example reads the chip identity, two status registers, and a battery percentage, and it writes no register.

## Decision

The bus task reads those four registers every two seconds between two contact readings, each in its own transfer as the example does.
A battery row of the system list opens a view of the percentage and the charge mode.
A chip of another identity, a refused transfer, or a percentage past 100 shows that the device read no battery.

## Alternatives

A level on every layer view would crowd the volume arc.
A power-off command would need a register that no saved source of the publisher writes.

## Consequences

The system list holds five rows, the most that a list takes without a way to both ends.

## Confirmation

Codec tests of each charge mode and runtime cases of a charging and a dead power manager.
A device session has to show a percentage that follows the battery charge.
