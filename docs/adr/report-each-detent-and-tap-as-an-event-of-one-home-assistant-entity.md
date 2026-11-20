---
date: 2026-11-20
---

# Report each detent and tap as an event of one Home Assistant entity

## Status

Proposed.

## Context

Home Assistant has to find the knob through Message Queuing Telemetry Transport (MQTT) [discovery](https://www.home-assistant.io/integrations/mqtt/#mqtt-discovery), and an automation has to react to each detent and tap.
A [number](https://www.home-assistant.io/integrations/number.mqtt/) stops at its limits, and a [sensor](https://www.home-assistant.io/integrations/sensor.mqtt/) sends no update for a repeated value by default.

## Decision

One device discovery message announces the [event entity](https://www.home-assistant.io/integrations/event.mqtt/) `Dial` with the types `clockwise`, `counterclockwise`, and `tap`.
Each detent or tap publishes one event without the `retain` flag, because the entity discards replayed retained messages.
The [Event received](https://www.home-assistant.io/triggers/event.received/) trigger fires at each event of a chosen type.

## Alternatives

[Device triggers](https://www.home-assistant.io/integrations/device_trigger.mqtt/) also fire at each message, but they form no entity, take no availability topic, and need one discovery component for each trigger.
[Device automations](https://www.home-assistant.io/integrations/device_automation/) defer to purpose-specific triggers.

## Consequences

The knob takes no command, and the core holds the default discovery prefix and status topic.
Standard rotation types in Home Assistant would reopen this choice.

## Confirmation

The core tests compare whole topics and payloads, and a session with a broker and Home Assistant has to see an automation run at each detent.
