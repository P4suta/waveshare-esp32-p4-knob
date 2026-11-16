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

# Writes the device image of a variant to the device on a serial port, for example `just flash /dev/cu.usbmodem1101`.
[positional-arguments]
flash port variant="radio-a":
    cargo run --locked --target-dir target/xtask -p xtask -- flash "$1" "$2"
