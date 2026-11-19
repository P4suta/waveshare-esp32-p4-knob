---
date: 2026-11-20
---

# Drive the audio chips with traced register steps on the shared bus

## Status

Proposed.

## Context

Both audio chips sit on the bus that one task owns.
The publisher's codec device component 2.0.0-beta5 drives them on delivered boards.
Its bus control needs the newer bus driver, and the adapter's older driver stops a program that links both.
Its license limits use to the publisher's products, so the catalog saves none of its files.

## Decision

Hold each chip's register steps in a portable crate, compared with traces of the component's drivers.
The trace gate retrieves those drivers by digest, where the earlier trace record compiles saved ones.
The bus task writes the steps, and one stream port carries samples once its clocks run.

## Alternatives

Linking the component behind a custom control would move codec transfers outside the bus task and add a restricted prerelease dependency.
Saving its files would reverse the catalog's license choice.

## Consequences

A checkout's first trace run needs the network.
The committed traces and steps derive from a restricted driver.

## Confirmation

The trace gate fails on an absent file, an altered file, or a drifted trace.
Reconsider when a device session contradicts a traced step.
