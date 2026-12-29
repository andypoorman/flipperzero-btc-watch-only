FROM debian:bookworm-slim

# Must match app/rust-toolchain.toml so container runs need no toolchain download.
ARG RUST_NIGHTLY=nightly-2025-08-31
ARG APP_TARGET=thumbv7em-none-eabihf

ENV CARGO_HOME=/usr/local/cargo \
    RUSTUP_HOME=/usr/local/rustup \
    PATH=/usr/local/cargo/bin:${PATH}

RUN apt-get update \
    && apt-get install -y --no-install-recommends \
        ca-certificates \
        curl \
        file \
        git \
        pkg-config \
        libssl-dev \
        python3 \
        build-essential \
        xz-utils \
    && rm -rf /var/lib/apt/lists/*

RUN curl https://sh.rustup.rs -sSf | sh -s -- -y --profile minimal --default-toolchain none \
    && rustup toolchain install ${RUST_NIGHTLY} --profile minimal \
    && rustup default ${RUST_NIGHTLY} \
    && rustup target add --toolchain ${RUST_NIGHTLY} ${APP_TARGET} \
    && rustup component add --toolchain ${RUST_NIGHTLY} llvm-tools

WORKDIR /workspace

CMD ["/bin/bash"]
