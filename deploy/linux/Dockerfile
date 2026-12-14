# Relay community server for an always-on Linux host.
# Build from the repository root:
#   docker build -f deploy/linux/Dockerfile -t relay-server .
ARG RUST_IMAGE=rust:1.97-bookworm
ARG RUNTIME_IMAGE=debian:bookworm-slim
FROM ${RUST_IMAGE} AS build
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY .cargo .cargo
COPY crates crates
COPY vendor vendor
COPY assets/security assets/security
RUN cargo build --release --locked -p relay-server \
    && install -Dm755 target/release/relay-server /out/relay-server

COPY iroh-helper iroh-helper
RUN cargo build --manifest-path iroh-helper/Cargo.toml --release --locked --bin relay-iroh \
    && install -Dm755 iroh-helper/target/release/relay-iroh /out/relay-iroh

FROM ${RUNTIME_IMAGE}
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 --home-dir /data --shell /usr/sbin/nologin relay \
    && mkdir -p /data && chown relay:relay /data && chmod 700 /data
COPY --from=build /out/relay-iroh /usr/local/bin/relay-iroh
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
