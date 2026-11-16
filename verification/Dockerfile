FROM rust:1.99.1-trixie@sha256:8a4e90c7946b74626488b1446f712c0fe0ed1a596cbd3d871684bc9c5433ae07

ENV CARGO_BUILD_JOBS=2
RUN cargo install --locked kani-verifier --version 0.68.0 \
    && cargo kani setup \
    && cargo install --locked cargo-mutants --version 27.1.0 \
    && cargo install --locked cargo-fuzz --version 0.13.2 \
    && rustup toolchain install nightly-2026-08-21 --profile minimal --component miri,rust-src

# Each tool starts once during the build, so an image with a tool that can't run on its base fails here.
# The components of the pinned toolchain come with the image, so a run downloads none.
# Each interpreter run prepares its own sysroot, because one prepared here outside the project carries other settings.
RUN rustup component add --toolchain 1.99.1 clippy rustfmt \
    && cargo kani --version \
    && cargo mutants --version \
    && cargo fuzz --version \
    && cargo +nightly-2026-08-21 miri --version

WORKDIR /work
