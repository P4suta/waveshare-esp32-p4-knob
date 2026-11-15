---
date: 2026-11-16
---

# Vendor patched framework crates for the host radio

## Status

Accepted.

## Context

`esp-idf-svc` 0.53.0 and `esp-idf-hal` 0.47.0 exclude their Wi-Fi, Bluetooth, and modem wrappers on the ESP32-P4 unless `esp_wifi_remote` is present.
With `esp-extconn`, the framework's ordinary radio interfaces run on the ESP32-P4, so the wrappers apply once their gates admit the host radio.
The publisher patches `esp-extconn` 0.3.3 so that a station join succeeds on framework releases from 6.0.

## Decision

Vendor both crates from their crates.io archives and record each change in `UPSTREAM.toml`.
Extend the gates with the `esp_idf_esp_host_wifi_enabled` and `esp_idf_bt_controller_disabled` flags.
Start Bluedroid without the controller calls that the host-only build lacks.
Carry the peer address on the pairing request event and answer it.
Vendor `esp-extconn` 0.3.3 with the publisher's patch enabled.

## Alternatives

Raw bindings would duplicate the release-specific setup that `esp-idf-svc` maintains.
Adding `esp_wifi_remote` would conflict with the host radio.
Waiting for upstream leaves the radio unavailable on arrival.

## Consequences

Each crate update needs the changes reapplied.
Radio behavior stays unproven until a device session.

## Confirmation

The firmware gate links the patched wrappers for three variants and fails when a controller symbol appears.
Reconsider when an upstream release admits the host radio.
