---
name: waveshare-esp32-p4-knob
description: Develop the Rust firmware, simulator, and Mac tools for the Waveshare ESP32-P4 1.75-inch knob display.
---

# Device development

The device is a programmable desk knob that sends keyboard, media, and pointer input to a host over USB and Bluetooth.
The host simulator and the device run the same Rust decision and drawing code.
The firmware runs on the Espressif framework because the radio stack exists there alone.

Read [hardware](references/hardware.md) before changing pins, panel commands, bus devices, storage, power, or the coprocessor link.
Read [development](references/development.md) for the workspace rules, toolchains, and commands.
Read [verification](references/verification.md) when changing a contract or reporting verification.
Read [interaction](references/interaction.md) before changing knob steps, gestures, bindings, reports, targets, text, or screens.
The [source inventory](references/sources.toml) identifies source versions, licenses, dates, model scope, and open physical assumptions.
Use the [preserved source catalog](references/source-catalog.md) to find the saved publisher files.
The [private copy manifest](references/private-copies.toml) names the digest and the private place of each source whose terms keep its bytes out of the repository.
Read the [part facts](references/parts.md) for the pins, addresses, registers, timings, and limits of each part and the record of each source.
Read the saved edition before following a publisher address.
Keep saved source bytes intact and record interpretations in the authored references.

Keep the decision core dependency-free and `no_std`.
Convert external input into validated values before dispatching an event.
Derive knob steps from timestamped switch samples, and never assume that timestamps increase.
Take pins, active levels, bus addresses, and timings from `crates/p4knob-bsp`, and bind each firmware pin with its `wire!`.
Take panel, controller, and codec sequences from `crates/co5300`, `crates/cst9217`, `crates/es8389`, and `crates/es7210`.
Write the driver traces again after changing a preserved driver, a recorded unsaved file, a stub, or a harness.
Run device behavior through the ports of `crates/device-runtime`, and give each new peripheral a port, a fake, an end-to-end case, and a registry record.
Name the firmware adapter of each port in that record, or its placeholder with the issue that replaces it.
Record each foreign call in `verification/unsafe.toml` under its module in `firmware/src/ffi`.
Build each output pin through the helper of `firmware/src/output.rs`, which takes the first level of its wire from the board crate.
Give each new input a script command and each new output a log line in `crates/preview`, and name both in the registry.
Give each new setting a short list of values in the core, its words in `crates/device-ui`, and a place in a settings facet of the registry.
Show a setting on the system list once it has an effect on the device.
Give each new built-in soft key a place on a page of the built-in profile and its bytes in the test of that profile.
Cite its chord or usage in the interaction reference.
Keep each built-in name within the width of its place, because the interface tests reject a view that cuts a text.
Replay an event script with `mise x -- just sim` to see a change, and keep a fixture log after viewing its exported image.
Keep one owner of the shared bus, of regulator channel 4, and of the card and coprocessor host.
Guard the system timer while the vibration motor runs.
Use black and white for authored screens.

Define a behavioral contract and run its failing test before adding behavior.
Use `mise x -- just check` for host checks.
Keep a physical claim open until a device acceptance record supplies the measurement.
