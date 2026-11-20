---
date: 2026-11-21
---

# Announce the dial at each broker connection and each Home Assistant start

## Status

Proposed.

## Context

Home Assistant [warns](https://www.home-assistant.io/integrations/mqtt/#using-retained-state-messages) that retained messages create ghost entities, and its `online` at each start can [trigger discovery](https://www.home-assistant.io/integrations/mqtt/#use-the-birth-and-will-messages-to-trigger-discovery).
The client of the framework connects again on its own.

## Decision

A kept broker starts one client once the link is up, and the client runs until a forget.
The broker publishes a retained `offline` on the availability topic for a client that leaves without a word.
At each connection and each `online`, the knob publishes the discovery payload, which the broker forgets, and then a retained `online`, both at least once.
Each event leaves at most once, and the broker keeps none.
A forget or a new broker publishes `offline` before the client stops.
The client takes plain TCP.

## Alternatives

Retained discovery needs no republish and leaves a ghost device.
At-least-once events can run an automation twice.
TLS needs a certificate store on the device.

## Consequences

A password crosses the network unencrypted, so the broker belongs on a trusted network.

## Confirmation

Core and runtime tests, and a session with Mosquitto and Home Assistant in containers.
Reconsider for a broker outside the home network.
