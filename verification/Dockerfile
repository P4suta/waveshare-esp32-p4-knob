FROM rust:1.100.1-trixie@sha256:df62ac7989cb1de3fe91497ed50fdb5148534baafcb75bdabef0a5f7b965f7a2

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

RUN rustup component add --toolchain 1.99.1 clippy rustfmt \
    && cargo kani --version \
    && cargo mutants --version \
    && cargo fuzz --version \
    && cargo "+$NIGHTLY" miri --version

WORKDIR /work
