# Verification and acceptance

## Fast gate

Run `mise x -- just check` for formatting, strict Clippy, host tests, the documentation gate, the coverage table comparison, the driver trace comparison, the pin binding check, and workflow linting.
Run `mise x -- just dependencies` to check the lockfile, the license and source policy, and secrets.
The dependency task clones an isolated RustSec snapshot and prints its commit.
Vulnerabilities, unsound dependencies, and rejected licenses fail the check, and maintenance advisories stay visible as warnings.

## Driver traces

`verification/vendor-trace` holds one harness for the preserved panel driver and one for the preserved controller driver.
`mise x -- just traces` compiles each driver on the host, runs it, and writes what it did under `verification/vendor-trace/traces`.
`mise x -- just traces check` compares the committed traces with a new run, and the fast gate runs that comparison.
A trace holds pin levels, waits in milliseconds, commands, and bus transfers in the order of the driver's calls.
The harness compiles the framework's own bus channel, channel dispatch, check macros, command numbers, and interface headers from the preserved files.
The controller harness stops unless the driver's channel settings equal the ones of the saved device definition.
A recording panel stands in for the framework's pixel stream panel, so the panel trace shows what the driver adds and nothing about that panel.
The controller trace holds the bytes of each bus transfer as the framework frames them.
The stub headers supply types, and the recorder writes one line for each pin change, wait, and transfer.
A script answers each read and makes chosen transfers fail, and a run stops when a script entry stays unused.
One tick is one millisecond in the stubs, so a trace holds the wait that a driver asks for.
The command checks the inventory digests before it compiles, and it fails without a C compiler.
It turns three warnings into errors: an implicit declaration, a pointer of another type, and an integer in a pointer's place.
A stub that no longer fits a driver then stops the run.
It runs each harness with the address and undefined behavior sanitizers.
It rejects a trace that lacks a section, holds a section out of place, or differs from the committed one.
The codec tests write each step in the format of the trace and compare both line by line.
A trace shows what the publisher's source does on a host compiler, and it shows nothing about the delivered chips.
The driver writes the controller's identity answers to its log alone, so the identity reading follows the source without a trace.

## Firmware gate

Run `mise x -- just firmware` to build the bring-up image for every variant.
The command checks each merged image for the flash size, the chip, the lowest accepted revision, and the framework release.
It also requires the bootloader to end before the partition table.
It checks the generated configuration for the host radio, both Bluetooth input transports, and the coprocessor pins of the board crate.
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

The trace tests reject a line before the first section, a repeated section, an empty section, and a missing section.
They reject a section out of place, an absent trace, and a trace that differs at any line.
The command tests reject a trace check without a compiler.
The panel codec tests reject a reset, a start, a brightness, or a display command that differs from the trace.
They reject a start that changes more than the brightness, and a percentage past 100.
The controller codec tests reject a start or a report exchange that differs from the trace.
They compare 468 report rows with the driver, across positions, status bytes, contact counts, and acknowledge bytes.
They reject a release from a wrong acknowledge byte, and they hold the retry numbers to the trace.
The board tests reject two wires on one pin, two devices at one bus address, and a wire or level that differs from the hardware reference.
They reject a reset pin, a reset level, an interrupt edge, a bus address, or a bus rate that differs from the traces.
They reject a mirrored point off the panel and a point from a position past the panel.
They hold the publisher's generic layer to one pixel past each mirrored point, which records the difference between both publisher sources.
They reject a knob detent without one step and a key press without one press at the board's sample periods.
The console tests reject a line that exceeds the buffer, a line that isn't text, and a line with a control character.
They reject a changed network name or password, a name or a password of a wrong length, and an unknown command.
They reject a debug form that shows a password, a broker address, or a typed byte.
The binding tests reject a pin field outside the wire macro, and the fast gate applies them to the firmware source.
Temporary changes showed each build gate fail once.
The changes were two wires on one pin, a pin field with another wire, and a coprocessor wire that the generated configuration lacks.
They were also a drifted trace and a harness without a required section.

## Completion before device delivery

Separate published requirements, executed software checks, and measurements from the delivered unit.
Keep unrun, failed, inconclusive, and physically unverified checks distinct.
The hosted workflows haven't run, because the repository has no remote.
The trace gate ran on the development host alone, so its compiler and sanitizer run on the hosted Linux runner stays unrun.
The [device record](../../../../docs/acceptance/device-measurements.toml) holds observations from a device session and starts without any.
