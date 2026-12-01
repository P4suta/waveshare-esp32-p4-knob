default:
    @just --list

check:
    cargo run --locked --target-dir target/xtask -p xtask -- check

docs:
    cargo run --locked --target-dir target/xtask -p xtask -- docs

dependencies:
    cargo run --locked --target-dir target/xtask -p xtask -- dependencies

sources:
    cargo run --locked --target-dir target/xtask -p xtask -- sources fetch

assets *check:
    cargo run --locked --target-dir target/xtask -p xtask -- assets {{ check }}

traces *check:
    cargo run --locked --target-dir target/xtask -p xtask -- traces {{ check }}

peripherals:
    cargo run --locked --target-dir target/xtask -p xtask -- peripherals

screens:
    cargo run --locked --target-dir target/xtask -p xtask -- screens

[positional-arguments]
sim *args:
    cargo run --locked --target-dir target/xtask -p xtask -- sim "$@"

sim-arguments:
    cargo run --locked --target-dir target/xtask -p xtask -- sim-arguments

# Talks to the device or the simulator over the host link, for example `just knobctl --port /dev/cu.usbmodem1101 status`.
[positional-arguments]
knobctl *args:
    cargo run --locked -p knobctl -- "$@"

firmware variant="all":
    cargo run --locked --target-dir target/xtask -p xtask -- firmware {{ variant }}

firmware-clippy variant="all":
    cargo run --locked --target-dir target/xtask -p xtask -- firmware-clippy {{ variant }}

firmware-probe:
    cargo run --locked --target-dir target/xtask -p xtask -- firmware-probe

# Downloads the pinned emulator for this host, checks its digest, and unpacks it under target/emulator.
emulator:
    cargo run --locked --target-dir target/xtask -p xtask -- emulator

assistant-session:
    cargo run --locked --target-dir target/xtask -p xtask -- assistant-session

# Builds the image of the bounded verification and records its identity under target.
verification-image:
    cargo run --locked --target-dir target/xtask -p xtask -- verification-image

proofs:
    cargo run --locked --target-dir target/xtask -p xtask -- proofs

# Tests the mutants on the core lines that changed since the base commit of the inventory, in one container.
mutations:
    cargo run --locked --target-dir target/xtask -p xtask -- mutations

# Tests every mutant of the core from the committed tree in the shards of the inventory, and records the commit as the next base.
campaign:
    cargo run --locked --target-dir target/xtask -p xtask -- campaign

fuzz:
    cargo run --locked --target-dir target/xtask -p xtask -- fuzz

miri:
    cargo run --locked --target-dir target/xtask -p xtask -- miri

# Refuses a bounded suite whose receipt is missing, records no pass, or names another inventory or other covered files, and a campaign of another commit than the base.
check-assurance:
    cargo run --locked --target-dir target/xtask -p xtask -- check-assurance

# Runs the fast gate in a new detached worktree of a revision, which holds no ignored file of this checkout, for example `just fresh-check HEAD`.
[positional-arguments]
fresh-check revision="HEAD":
    cargo run --locked --target-dir target/xtask -p xtask -- fresh-check "$1"

# Writes the device image of a variant to the device on a serial port, for example `just flash /dev/cu.usbmodem1101`.
[positional-arguments]
flash port variant="radio-a":
    cargo run --locked --target-dir target/xtask -p xtask -- flash "$1" "$2"
