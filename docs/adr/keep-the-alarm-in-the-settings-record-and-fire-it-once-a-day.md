---
date: 2026-11-16
---

# Keep the `Alarm` time in the settings record and fire it once a day

## Status

Proposed.

## Context

The tool has to keep its time across a restart, and the wall clock moves by about a second at each host time and each start.

## Decision

The settings record keeps the set minute and the armed flag in format 2, and format 1 reads as no record, since no device stored one.
An armed tool fires on a reading inside the set minute after a reading before it, once for each occurrence of that minute.
A disarmed tool takes steps of 5 minutes, or an hour under a held contact, and a firing signals like a timer end.

## Alternatives

A record of its own would keep the settings format, at the cost of a second store key.
A one-shot tool would write at each firing.

## Consequences

A start inside the set minute skips that day, as does a correction past the whole minute.

## Confirmation

Core tests of corrections both ways, a first reading inside the minute, and midnight, and runtime cases of a firing and a restart.
Reconsider when a device stores format 1 or audio output lands.
