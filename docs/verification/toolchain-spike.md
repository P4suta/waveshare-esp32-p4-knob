# Toolchain spike

The spike built the bring-up image on November 16, 2026.
The host Mac uses Apple silicon and runs release 27.2.1 of macOS.
Every result below comes from a compile, a link, or an image inspection, and no image has run on a device.

## Compiler and framework

The dated nightly `nightly-2026-10-19` reports `rustc 1.101.0-nightly (b6eeb93c9 2026-10-18)`.
It rebuilt the standard library for `riscv32imafc-esp-espidf` without the Espressif compiler fork.
`esp-idf-sys` 0.38.1 installed framework release `v5.5.6` and its C toolchain into `firmware/.embuild` with Python 3.13.7.
The first build of an empty program took about four minutes, and later variant builds took between one and six minutes.
A build under the host toolchain failed with a missing `core` crate, because stable Cargo ignores the setting that rebuilds the standard library.
`xtask` names the firmware toolchain explicitly for that reason.

## Radio wrappers

The vendored `esp-idf-hal` and `esp-idf-svc` changes compile the modem, `EspWifi`, `BtDriver`, and the Bluetooth Low Energy (BLE) scanning interface for the ESP32-P4 with the host radio.
The bring-up program links those wrappers, `esp_extconn_init`, and the closed host Wi-Fi libraries into one image.
The link establishes symbol compatibility alone, and no radio operation has run.

## Composite device port

The `knob_usb` component builds raw TinyUSB 0.21.0~2 with one descriptor for the input, host link, and music controller interfaces.
The bring-up program starts the device port and queues one volume report when the `BOOT` key closes.
No host has enumerated the device, so the endpoint budget of the port stays an open question.

## Image checks

`mise x -- just firmware` passed for the `radio-a`, `radio-b`, and `idf61` variants.
Each merged image has 33,554,432 bytes, a bootloader and an app for chip identifier `0x0012`, and an app header that accepts revision 3.0 and newer.
The app descriptors report `v5.5.6` for `radio-a` and `radio-b` and `v6.1` for `idf61`.
Each bootloader ends before the partition table at `0x8000`.
Each program links the radio and USB entry points that the command requires, and none links `esp_bt_controller_init` or `i2c_acquire_bus_handle`.
The image check first failed because `espflash` wrote a lowest revision of 0.0, and the command now passes `--min-chip-rev 3.0`.
The `radio-b` variant took `esp-extconn` 0.4.0 from the component registry, and the `idf61` variant selected the newlib C library.

## Limits

The component lock file changes with every variant, so `.gitignore` excludes it and the manifests pin exact component releases.
The spike ran no target emulation.
The bring-up console doesn't yet cover a Bluetooth input device, the display link, audio, or the card slot.
