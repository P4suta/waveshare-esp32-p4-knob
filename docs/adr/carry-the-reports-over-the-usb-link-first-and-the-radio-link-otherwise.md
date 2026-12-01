---
date: 2026-11-20
---

# Carry the reports over the wired link first and the radio link otherwise

## Status

Accepted.

## Context

The plan sends the reports over the radio while no USB host holds the device.
Each report carries the count of link changes, so no report crosses a loss, and each new link starts with the releases.
A radio host stays connected when the USB link takes over.

## Decision

A function of the core chooses the carrying link: the USB link while a host holds it, and the radio link otherwise.
The link task gives the core a loss and a new link at each change of the carrying link.
A link that stops carrying while its host stays takes the releases first.
A change of the other link reaches the core as nothing.

## Alternatives

Sending each report over both links doubles each stroke for a host that holds both.
The last link that came up would hand the knob of the cabled desk to a radio host.

## Consequences

A switch costs a round of releases on each link that holds a host.

## Confirmation

The cross-link cases, and a session with one host on the cable and one on the radio.
