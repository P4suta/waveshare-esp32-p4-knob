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
