# Toolchain spike

The spike built the bring-up image on November 16, 2026.
The host Mac uses Apple silicon and runs release 27.2.1 of macOS.
Every result below comes from a compile, a link, an image inspection, or an emulator run.
No image has run on a device.

## Compiler and framework

The dated nightly `nightly-2026-10-19` reports `rustc 1.101.0-nightly (b6eeb93c9 2026-10-18)`.
It rebuilt the standard library for `riscv32imafc-esp-espidf` without the Espressif compiler fork.
`esp-idf-sys` 0.38.1 installed framework release `v5.5.6` and its C toolchain into `firmware/.embuild` with Python 3.13.7.
The first build of an empty program took about four minutes, and later variant builds took between one and six minutes.
A build under the host toolchain failed with a missing `core` crate, because stable Cargo ignores the setting that rebuilds the standard library.
`xtask` names the firmware toolchain explicitly for that reason.

## Radio wrappers

The vendored `esp-idf-hal` and `esp-idf-svc` changes compile the modem, `EspWifi`, `BtDriver`, and the Bluetooth Low Energy (BLE) interfaces for the ESP32-P4 with the host radio.
The bring-up program links those wrappers, `esp_extconn_init`, and the closed host Wi-Fi libraries into one image.
The link establishes symbol compatibility alone, and no radio operation has run.

## Bluetooth input device

The `ble hid` command starts the framework's input device profile over BLE.
It advertises the input service, bonds without a passkey, and advertises again after a host leaves.
The framework's example answers each pairing request with the peer address, and the vendored `EspBleGap` event carried no address.
The vendored crate now carries the address on the event and has a function that answers the request.
The `bt hid` command starts the same profile over Classic Bluetooth, which serves as the alternative when the coprocessor refuses the peripheral role.
Both commands serve the report descriptor of the portable core, as the USB input interface does, so every link shares report identifiers.
The `BOOT` key sends one volume step to the USB host and to a connected radio host.
No pairing has run, because the profile needs the radio.

## Composite device port

The `knob_usb` component builds raw TinyUSB 0.21.0~2 with one descriptor for the input, host link, and music controller interfaces.
The bring-up program starts the device port and queues one volume report when the `BOOT` key closes.
No host has enumerated the device, so the endpoint budget of the port stays an open question.

## Onboard and network probes

The `display probe` command powers the panel interface, starts the display link, reads the panel's power mode, and allocates one frame buffer.
The `card info` command reads the card's capacity and counts the entries of its root directory.
The `audio clock` command runs the audio clocks for one second of silence.
The `ota slots`, `sntp sync`, and `mqtt` commands report the update slots, synchronize the clock, and connect to a message broker.
Framework release `v6.1` no longer carries the message client, so the `idf61` variant takes `espressif/mqtt` 1.1.0 from the component registry.
The card host and the radio link share one bus controller.
At release `v5.5.6`, the controller accepts a second initialization, and the vendored driver crate stops the whole controller when its card driver drops.
The card probe refuses to run after the radio starts for that reason, and the card adapter has to remove the limit.

## Image checks

`mise x -- just firmware` passed for the `radio-a`, `radio-b`, and `idf61` variants.
Each merged image has 33,554,432 bytes, a bootloader and an app for chip identifier `0x0012`, and an app header that accepts revision 3.0 and newer.
The app descriptors report `v5.5.6` for `radio-a` and `radio-b` and `v6.1` for `idf61`.
Each bootloader ends before the partition table at `0x8000`.
Each program links 25 required entry points, and none links `esp_bt_controller_init` or `i2c_acquire_bus_handle`.
The required entry points cover the radio, both Bluetooth input transports, the USB classes, the display link, the card, audio, updates, and the message client.
The image check first failed because `espflash` wrote a lowest revision of 0.0, and the command now passes `--min-chip-rev 3.0`.
The `radio-b` variant took `esp-extconn` 0.4.0 from the component registry, and the `idf61` variant selected the newlib C library.
`mise x -- just firmware-clippy` passed for the same three variants.

## Stale component builds

The framework build tracks no component source.
An edit to the `knob_usb` component left the earlier C build in place, and the gate would have judged stale code.
`xtask` now names the component manifest after a digest of every component file, and the build reruns when that name changes.
A test requires a new name after any change to a component path or its bytes.

## Emulator probe

`mise x -- just firmware-probe` passed with `qemu-system-riscv32` from Espressif release `esp-develop-9.2.2-20261109`.
The archive for Apple silicon has the SHA-256 digest `18b6b9dc75463abce3a2f4c41feb93cc3c400938ced7d60e2cd7634622e250d7`.
The emulator loads the boot code of chip revision 3.1 and runs both cores.
The probe program printed two cores and revision 301.
Its 100 ms timer fired after 101 ms under the firmware's executor.
The framework's report map parser found the keyboard input with 8 bytes and the keyboard output with 1 byte in both protocols.
It found the consumer control input with 2 bytes and the pointer input with 5 bytes, and 3 bytes in the boot protocol.
The probe also starts the display link with the board's settings.
The first run stopped in `_mipi_dsi_ll_set_phy_pllref_clock_source`, because the vendored driver crate defaults to a reference clock that the revision 3 driver rejects.
The board settings now leave the choice to the framework, as the publisher's code does, and the probe reports an accepted clock source.
The same stop would have ended the bring-up program at its `display probe` command on the device.
Three differences from the device let the emulator reach the program.
The `emulator` variant continues without external RAM, because the emulator models no such part.
The image fills 8 MB, because the emulator's 16 MB flash part needs a vendor driver that the ESP32-P4 build leaves out.
The fuse image marks block version 1, because startup otherwise calibrates the analog converter, which the emulator doesn't model.
The emulator models no radio, USB port, or display link, so the bring-up console itself hasn't run.

## Coprocessor start without a coprocessor

The probe program starts the coprocessor on a thread of its own and waits up to 40 seconds for the outcome.
The emulated chip holds no coprocessor, so each attempt of the component to start the slave timed out with `0x107`.
The component tried the slave ten times, with two bus waits of one second and a pause of half a second in each try.
It then sent the reset command of the bus without an answer and returned `ESP_ERR_TIMEOUT` after about 26 seconds.
The program went on to its end, so a failed start returns its error and stops nothing.
The start kept the second core busy for that time, so the task watchdog reported the idle task of that core every five seconds.
The watchdog of the configuration only reports, so the reports stopped nothing.
The publisher's component stopped the program when the bus host or its slot failed to start, through `ESP_ERROR_CHECK`, and the emulated chip passed both.
Its Wi-Fi transport also stops the program on a frame longer than its transfer buffer, through `abort`.
Every other failure of the component returns an error to its caller.

A second start after a failed one failed at once with `ESP_FAIL`, because the failed start had kept regulator channel 4 and the bus host.
A retry of the radio could then never take the link, so the vendored copy now hands both back after a failed start.
The vendored copy also returns the error of a failed bus host or slot start in place of stopping the program.
After that change, the second start took channel 4 again and met the same `ESP_ERR_TIMEOUT` as the first, about 25 seconds later.
The `radio-b` variant takes release 0.4.0 from the component registry, which keeps the publisher's paths.
The regulator driver warned that the voltage of channel 4 was 0 when the component claimed it, and no device has shown what that warning means.

## Limits

The component lock file changes with every variant, so `.gitignore` excludes it and the manifests pin exact component releases.
`mise` doesn't install the emulator, so `mise x -- just emulator` downloads the pinned release and checks its digest.
The hosted check workflow builds no firmware, so every firmware build in this record ran on the development host.
Every radio, USB, display, card, and audio command waits for a device session.
