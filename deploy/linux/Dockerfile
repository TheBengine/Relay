# Relay community server for an always-on Linux host.
# Build from the repository root:
#   docker build -f deploy/linux/Dockerfile -t relay-server .
ARG RUST_IMAGE=rust:1.97-bookworm
ARG RUNTIME_IMAGE=debian:bookworm-slim

# Docker keeps the result of a step until something copied before it changes.
# So the helper has a stage of its own, and the server's libraries are built
# before Relay's own code is copied: a change to the server builds only that.
FROM ${RUST_IMAGE} AS build-iroh
WORKDIR /src
COPY iroh-helper iroh-helper
RUN cargo build --manifest-path iroh-helper/Cargo.toml --release --locked --bin relay-iroh \
    && install -Dm755 iroh-helper/target/release/relay-iroh /out/relay-iroh

FROM ${RUST_IMAGE} AS build
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY .cargo .cargo
COPY vendor vendor
COPY crates/relay-audio-models/Cargo.toml crates/relay-audio-models/
COPY crates/relay-client/Cargo.toml crates/relay-client/
COPY crates/relay-crypto/Cargo.toml crates/relay-crypto/
COPY crates/relay-fluxer-bridge/Cargo.toml crates/relay-fluxer-bridge/
COPY crates/relay-fluxer-dev/Cargo.toml crates/relay-fluxer-dev/
COPY crates/relay-protocol/Cargo.toml crates/relay-protocol/
COPY crates/relay-server/Cargo.toml crates/relay-server/
COPY crates/relay-updater/Cargo.toml crates/relay-updater/
# Empty crates in the place of Relay's own, removed again once the libraries
# are built. Cargo wants to see every crate of the workspace.
RUN for crate in crates/*; do mkdir -p $crate/src; touch $crate/src/lib.rs; echo 'fn main() {}' > $crate/src/main.rs; done \
    && cargo build --release --locked -p relay-server \
    && cargo clean --release --locked -p relay-server -p relay-protocol -p relay-crypto \
    && rm -r crates
COPY crates crates
COPY assets/security assets/security
RUN cargo build --release --locked -p relay-server \
    && install -Dm755 target/release/relay-server /out/relay-server

FROM ${RUNTIME_IMAGE}
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 --home-dir /data --shell /usr/sbin/nologin relay \
    && mkdir -p /data && chown relay:relay /data && chmod 700 /data
COPY --from=build-iroh /out/relay-iroh /usr/local/bin/relay-iroh
COPY --from=build /out/relay-server /usr/local/bin/relay-server
COPY --chmod=755 deploy/linux/entrypoint.sh /usr/local/bin/relay-entrypoint
COPY LICENSE THIRD_PARTY_NOTICES.txt /usr/share/doc/relay/
USER relay
VOLUME /data
# 4580 = HTTP/WebSocket API, 4581 = voice (UDP)
EXPOSE 4580/tcp 4581/udp
# --status checks that the running server answers and is this exact instance.
HEALTHCHECK --interval=30s --timeout=10s --start-period=20s --retries=3 \
    CMD ["relay-server", "--data", "/data", "--status"]
# SIGTERM (docker stop) triggers the same graceful shutdown as Ctrl+C.
STOPSIGNAL SIGTERM
ENTRYPOINT ["/usr/local/bin/relay-entrypoint"]
