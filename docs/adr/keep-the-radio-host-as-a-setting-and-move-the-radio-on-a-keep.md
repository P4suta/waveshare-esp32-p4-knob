---
date: 2026-11-20
---

# Keep the radio host as a setting and move the radio on a keep

## Status

Proposed.

## Context

The plan gives the radio three hosts, and a switch must leave no key down on the host that loses the link.
A highlight previews some settings before a key keeps them.

## Decision

The settings record keeps the radio host, and the Bluetooth list offers it as a setting that waits for the `BOOT` key.
The link task sends the releases to a radio host that carries, asks the radio for the next host, and counts the radio as lost until that host comes up.
The adapter drops each change of an earlier host, so a late change never counts for the next one.

## Alternatives

A preview of the host would switch the radio at each step of the highlight.
A host outside the settings record would reset at each restart.

## Consequences

The settings record grows to format 4, so a record of format 3 reads as none.
A switch costs a round of releases on the previous host.

## Confirmation

The radio host cases, and a session that switches between two paired hosts.
