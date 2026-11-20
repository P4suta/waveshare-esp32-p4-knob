---
date: 2026-11-21
---

# Give each radio host an address of its own and a fresh one for each pairing

## Status

Proposed.

## Context

The radio keeps three hosts and carries the reports to the chosen one.
The pinned Bluetooth stack keys each bond by the peer address, and its input profile accepts the first central that connects.
A pairing keeps the earlier bond until a new host bonds.

## Decision

Each host slot advertises its own static random address, which the core derives from the chip address, the slot, and a pairing count.
A slot with a bond accepts no pairing, and a pairing advertises the next count, so the earlier host can't reconnect into it.
A new bond moves the slot to that count, drops the earlier bond, and clears another slot of the same peer.

## Alternatives

One address with an accept list per slot needs address resolution in the controller and lets the earlier host take the pairing.

## Consequences

A host lists the device once for each slot that it bonded.

## Confirmation

Core tests of each transition, and a device session with two hosts.
Classic Bluetooth input stays the fallback, and a failed reconnect after a slot change reopens this decision.
