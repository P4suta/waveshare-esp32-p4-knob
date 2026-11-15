---
date: 2026-11-16
---

# Run firmware on the Espressif framework for the coprocessor radio

## Status

Accepted.

## Context

Wi-Fi and Bluetooth must work when the device arrives.
The [hardware reference](../../.agents/skills/waveshare-esp32-p4-knob/references/hardware.md) shows a classic ESP32 radio that `esp-extconn` loads at every boot.
The 802.11 stack runs on the ESP32-P4 as closed libraries from [`esp32-wifi-lib`](https://github.com/espressif/esp32-wifi-lib).
No Rust stack supports that arrangement.

## Decision

Build the firmware as a `std` Rust program on the Espressif framework through `esp-idf-sys`, `esp-idf-hal`, and `esp-idf-svc`.
Pin release `v5.5.6` and keep a `v6.1` build ready, because the publisher's examples use `v6.1`.
Keep the decision core, drawing, bus codecs, and runtime tasks in `no_std` crates without framework dependencies.

## Alternatives

Bare-metal `esp-hal` 1.2.2 matches the earlier terminal project but can't reach the radio.
Its panel driver also exposes no command path while the panel streams.
Porting the closed libraries to `esp-hal` adds untestable integration work.

## Consequences

The firmware needs a dated nightly compiler and the framework's C toolchain.
The firmware workspace confines `unsafe` to one registered directory.

## Confirmation

The toolchain spike links the radio, display, storage, and USB entry points for both releases.
Reconsider when a Rust stack supports this coprocessor.
