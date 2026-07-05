# AlertForge control plane — multi-stage production image.
#
# Builds the `alertforge-node` binary and ships it on a slim, non-root Debian base.

FROM rust:1.89-slim-bookworm AS build
RUN apt-get update \
    && apt-get install -y --no-install-recommends pkg-config \
    && rm -rf /var/lib/apt/lists/*
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY crates/ crates/
RUN cargo build --release -p alertforge-node \
    && strip target/release/alertforge-node

FROM debian:bookworm-slim AS runtime
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --uid 10001 --user-group --home-dir /nonexistent --no-create-home alertforge
COPY --from=build /app/target/release/alertforge-node /usr/local/bin/alertforge-node
USER 10001
EXPOSE 8080
ENV AF_BIND_ADDR=0.0.0.0:8080 RUST_LOG=info
ENTRYPOINT ["/usr/local/bin/alertforge-node"]
CMD ["serve"]
