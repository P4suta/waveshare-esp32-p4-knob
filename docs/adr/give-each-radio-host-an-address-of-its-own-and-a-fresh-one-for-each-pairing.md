---
date: 2026-11-21
---

# Give each radio host an address of its own and a fresh one for each pairing

## Status

Accepted.

## Context

The radio reports to one of three kept hosts.
The pinned stack keys each bond by the peer address, and its input profile accepts the first central.
The profile starts the security of each connection, so the radio can't refuse that pairing.

## Decision

Each slot advertises a static random address that the core derives from the chip address, the slot, and a pairing count.
A slot with a bond takes no new host, and a pairing advertises the next count, so the earlier host can't reconnect into it.
A new bond moves the slot to that count, drops the earlier bond, and clears another slot of the same peer.

## Alternatives

One address with an accept list per slot needs controller address resolution and lets the earlier host take the pairing.

## Consequences

A host lists the device once per bonded slot.
A dropped pairing leaves its keys in the stack.

## Confirmation

Core tests of each transition, and a device session with two hosts.
Classic Bluetooth input stays the fallback, and a failed reconnect after a slot change reopens it.
