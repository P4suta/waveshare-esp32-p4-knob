FROM rust:1.99.1-trixie@sha256:8a4e90c7946b74626488b1446f712c0fe0ed1a596cbd3d871684bc9c5433ae07

# `mise x -- just verification-image` passes these from `verification/inventory.toml`, and a build without them fails.
ARG NIGHTLY
ARG KANI_VERSION
ARG CARGO_MUTANTS_VERSION
ARG CARGO_FUZZ_VERSION

ENV CARGO_BUILD_JOBS=2
RUN cargo install --locked kani-verifier --version "$KANI_VERSION" \
    && cargo kani setup \
    && cargo install --locked cargo-mutants --version "$CARGO_MUTANTS_VERSION" \
    && cargo install --locked cargo-fuzz --version "$CARGO_FUZZ_VERSION" \
    && rustup toolchain install "$NIGHTLY" --profile minimal --component miri,rust-src

# Each tool starts once during the build, so an image with a tool that can't run on its base fails here.
# The components of the pinned toolchain come with the image, so a run downloads none.
# Each interpreter run prepares its own sysroot, because one prepared here outside the project carries other settings.
RUN rustup component add --toolchain 1.99.1 clippy rustfmt \
    && cargo kani --version \
    && cargo mutants --version \
    && cargo fuzz --version \
    && cargo "+$NIGHTLY" miri --version

WORKDIR /work
