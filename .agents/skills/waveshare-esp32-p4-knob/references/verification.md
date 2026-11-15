# Verification and acceptance

## Fast gate

Run `mise x -- just check` for formatting, strict Clippy, host tests, the documentation gate, and workflow linting.
Run `mise x -- just dependencies` to check the lockfile, the license and source policy, and secrets.
The dependency task clones an isolated RustSec snapshot and prints its commit.
Vulnerabilities, unsound dependencies, and rejected licenses fail the check, and maintenance advisories stay visible as warnings.

## Contracts

The source inventory tests reject each missing required field while the other fields hold.
They reject a preserved file without a digest, a malformed digest, a path outside the preserved directory, and a repeated path.
The preservation tests reject a missing file, a digest mismatch, and a file without a record.
The decision record tests reject a missing date, a malformed date, a missing title, a missing or misplaced section, and an empty section.
The command tests reject an unknown command, a missing command, and a surplus argument.

## Completion before device delivery

Separate published requirements, executed software checks, and measurements from the delivered unit.
Keep unrun, failed, inconclusive, and physically unverified checks distinct.
The hosted workflows haven't run, because the repository has no remote.
The [device record](../../../../docs/acceptance/device-measurements.toml) holds observations from a device session and starts without any.
