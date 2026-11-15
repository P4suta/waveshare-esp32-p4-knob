# Verification and acceptance

## Fast gate

Run `mise x -- just check` for formatting, strict Clippy, host tests, the documentation gate, the coverage table comparison, and workflow linting.
Run `mise x -- just dependencies` to check the lockfile, the license and source policy, and secrets.
The dependency task clones an isolated RustSec snapshot and prints its commit.
Vulnerabilities, unsound dependencies, and rejected licenses fail the check, and maintenance advisories stay visible as warnings.

## Firmware gate

Run `mise x -- just firmware` to build the bring-up image for every variant.
The command checks each merged image for the flash size, the chip, the lowest accepted revision, and the framework release.
It also requires the bootloader to end before the partition table.
It checks the generated configuration for the host radio, both Bluetooth input transports, and the coprocessor pin settings.
It lists every entry point that the program fails to link for the radio, both Bluetooth input transports, USB, the display link, the card, audio, updates, and the message client.
It rejects a program that links a Bluetooth controller symbol or a symbol of the second I2C driver generation.
Run `mise x -- just firmware-clippy` for strict Clippy on the firmware of every variant.
A cross-compile and a link don't verify electrical behavior or radio connectivity.
The [toolchain record](../../../../docs/verification/toolchain-spike.md) states what the spike observed.

## Emulator probe

Run `mise x -- just firmware-probe` to execute the probe program on an emulated ESP32-P4.
The command fails unless the transcript shows a chip of revision 3.0 or newer and the finish statement.
It also fails unless the 100 ms timer fires within 100 ms of its deadline.
It also requires the framework's report map parser to find the keyboard input and output, consumer control, and pointer reports of the shared report descriptor.
It requires the display link to take the board's reference clock source, because the framework stops the program on a source that the chip revision lacks.
A crash line or a bootloader error fails the run with that line.
The emulated chip models no radio, USB port, display link, or external RAM.
The probe covers startup, timers, and code that runs before a peripheral has to answer.
Read the framework source for every driver default on a new peripheral path, because a rejected value can stop the program before any hardware answers.

## Contracts

The source inventory tests reject each missing required field while the other fields hold.
They reject a preserved file without a digest, a malformed digest, a path outside the preserved directory, and a repeated path.
The preservation tests reject a missing file, a digest mismatch, and a file without a record.
The decision record tests reject a missing date, a malformed date, a missing title, a missing or misplaced section, and an empty section.
The command tests reject an unknown command, a missing command, a surplus argument, and a probe run without an emulator.
The image tests reject a wrong size for the expected flash part, a wrong chip, a wrong revision, a wrong framework release, a missing partition table, and an overlapping bootloader.
The firmware gate tests reject an unmet setting, a forbidden symbol, and each missing required symbol, and they require a new manifest name after any component input changes.
The probe tests reject a crash, each missing statement, an old chip revision, a timer outside its window, a rejected report map, and each missing report.
They also fix the fuse image that marks the emulated chip as revision 3.1 with a calibrated converter.
The vendor tests reject an unlisted change, a listed file without a change, a missing file, and an extra file.

The knob tests reject a detent without a step, a detent with two steps, and a pulse shorter than the hold.
They reject a step inside the spacing and a step from a clock fault.
The side key tests reject a second press from a held key, a press from a bounce, and an early press from a clock fault.
The gesture tests reject a contact outside the round panel, a tap after the finger moved away, and a gesture from a consumed contact.
The pump tests reject a press without its release and a queue beyond its slots.
The app tests reject a second report in flight, a report without a link, and a stale report after a lost link.
They reject a second name for the layer of one transition and a stroke ahead of the releases of a new link.
The record tests reject every truncated prefix, each envelope fault, each invalid field while the other fields hold, and arbitrary bytes.
The built-in profile tests reject an invalid profile, a record that doesn't decode back, and a path gesture without a second route.

The asset tests reject digits with unequal advances, a character without an outline, and bytes that are no font.
They reject another view box, a file without a path, and unreadable path data.
They reject a committed table that differs from a new generation, faces with different characters, and an icon without the coverage of a size.
The canvas tests reject a pixel off the round panel from any drawing call.
The shape tests compare every pixel of each shape with a floating point reference, and they reject ink from a shape without a size.
The text tests reject digits of unequal width, a text beyond its width, and a text off the panel.
The layout tests reject a target shorter than 96 pixels, a target that leaves the panel, and two targets closer than 14 pixels.
The screen tests reject a pixel more than half lit outside every target.
The frame test rejects a frame that differs from its recorded digest.
A digest shows that a frame stayed the same, so whoever changes a frame views its exported image before recording the new digest.

## Completion before device delivery

Separate published requirements, executed software checks, and measurements from the delivered unit.
Keep unrun, failed, inconclusive, and physically unverified checks distinct.
The hosted workflows haven't run, because the repository has no remote.
The [device record](../../../../docs/acceptance/device-measurements.toml) holds observations from a device session and starts without any.
