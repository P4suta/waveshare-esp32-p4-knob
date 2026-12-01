---
date: 2026-11-20
---

# Run the output path while a sound needs it and signal an end whatever the setting

## Status

Accepted.

## Context

The speaker gives a detent a tick and an end its tones.
An amplifier that stays on draws current and may hiss, and no device session has heard it.
The `Alarm` record and the tools record name audio output as their trigger to reconsider.

## Decision

A sound setting offers off and three loudness values, and it starts at off.
A tick takes the loudness in effect, and the signal plays loud whatever the setting, as the motor signal does.
The bus task starts the output path for a sound, and stops it after the last sample unless the setting is on.

## Alternatives

A path that always runs would keep the amplifier on under a setting of off.
One setting for ticks and signal would silence an end.

## Consequences

A signal under a setting of off waits for the codec sequences.
Loudness and pitch wait for a device session.

## Confirmation

End-to-end cases reject a path that outlives its sound and a silent end.
Reconsider when a device session hears a hiss, a pop, or a late signal.
