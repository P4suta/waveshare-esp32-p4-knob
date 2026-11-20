---
date: 2026-11-20
---

# Carry the reports over the wired link first and the radio link otherwise

## Status

Proposed.

## Context

The plan sends the reports over the radio while no USB host holds the device.
Each report carries the count of link changes, so no report crosses a loss, and each new link starts with the releases.

## Decision

A function of the core chooses the carrying link: the USB link while a host holds it, and the radio link otherwise.
The link task gives the core a loss and a new link at each change of the carrying link, so both guards hold across the links.
A change of the other link reaches the core as nothing.

## Alternatives

Sending each report over both links doubles each stroke for a host that holds both.
Letting the last link that came up carry the reports hands the knob of the cabled desk to a radio host.

## Consequences

A switch costs one round of releases on the next link.
A radio host gets no report while a USB host holds the device.

## Confirmation

The cross-link cases of the runtime, and a session with one host on the cable and another on the radio.
