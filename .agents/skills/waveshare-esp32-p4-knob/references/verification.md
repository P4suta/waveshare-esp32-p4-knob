# Verification and acceptance

## Fast gate

Run `mise x -- just check` for formatting, strict Clippy, host tests, the documentation gate, and workflow linting.
Run `mise x -- just dependencies` to check the lockfile, the license and source policy, and secrets.
The dependency task clones an isolated RustSec snapshot and prints its commit.
Vulnerabilities, unsound dependencies, and rejected licenses fail the check, and maintenance advisories stay visible as warnings.

## Firmware gate

Run `mise x -- just firmware` to build the bring-up image for every variant.
The command checks each merged image for the flash size, the chip, the lowest accepted revision, and the framework release.
It also requires the bootloader to end before the partition table.
It checks the generated configuration for the host radio and coprocessor pin settings.
It rejects a program that links a Bluetooth controller symbol or a symbol of the second I2C driver generation.
A cross-compile and a link don't verify electrical behavior or radio connectivity.
The [toolchain record](../../../../docs/verification/toolchain-spike.md) states what the spike observed.

## Contracts

The source inventory tests reject each missing required field while the other fields hold.
They reject a preserved file without a digest, a malformed digest, a path outside the preserved directory, and a repeated path.
The preservation tests reject a missing file, a digest mismatch, and a file without a record.
The decision record tests reject a missing date, a malformed date, a missing title, a missing or misplaced section, and an empty section.
The command tests reject an unknown command, a missing command, and a surplus argument.
The image tests reject a wrong size, a wrong chip, a wrong revision, a wrong framework release, a missing partition table, and an overlapping bootloader.
The vendor tests reject an unlisted change, a listed file without a change, a missing file, and an extra file.

## Completion before device delivery

Separate published requirements, executed software checks, and measurements from the delivered unit.
Keep unrun, failed, inconclusive, and physically unverified checks distinct.
The hosted workflows haven't run, because the repository has no remote.
The [device record](../../../../docs/acceptance/device-measurements.toml) holds observations from a device session and starts without any.
