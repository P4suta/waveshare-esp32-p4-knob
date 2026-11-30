---
date: 2026-12-01
---

# Show the clock in place of the layers without a host

## Status

Proposed.

## Context

Without a host that takes reports, a layer that sends reports does nothing, and its soft keys do nothing either.
The layer view named the missing host with `No host`, and a person asked to see the functions that work alone.

## Decision

While no host takes reports, the layer view shows the analog clock, which takes no step, gesture, or `BOOT` key.
The `PWR` key and `PullDown` open the system list, which offers `Keys` with a host alone.
A layer with an action for Home Assistant keeps its view, because the broker carries that action.

## Alternatives

The words `No host` keep every layer reachable and explain nothing that the person can use.
A dimmed layer would need gray, which the monochrome rule excludes.

## Consequences

A plug in the console orientation shows the clock, so the panel no longer names the missing host.
Profile and layer changes wait for a host.

## Confirmation

Core and runtime cases cover the clock, each input on it, the return of a host, and the key row.
Reconsider when a layer needs a host-free action beside Home Assistant.
