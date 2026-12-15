# syntax=docker/dockerfile:1

# Build stage. BoringSSL (through btls-sys) needs cmake and clang; bindgen needs libclang.
FROM rust:1-bookworm AS build
RUN apt-get update \
 && apt-get install -y --no-install-recommends cmake clang libclang-dev perl \
 && rm -rf /var/lib/apt/lists/*
WORKDIR /src
# Only what the build reads, so documentation edits do not invalidate the cached build.
COPY Cargo.toml Cargo.lock ./
COPY crates crates
# Patched crates referenced by [patch.crates-io] in Cargo.toml.
COPY vendor vendor
COPY ui/dist ui/dist
# On small machines pass --build-arg BUILD_JOBS=1; the final link needs about 2 GB of memory.
ARG BUILD_JOBS
RUN cargo build --release --locked -p cliproxy ${BUILD_JOBS:+--jobs "$BUILD_JOBS"} \
 && install -m 0755 target/release/cliproxy /usr/local/bin/cliproxy
# Jailbreaks is a native cdylib plugin: name it after the workspace version so the
# plugin loader accepts it.
ARG JAILBREAKS_VERSION=0.1.0
RUN cargo build --release --locked -p cpa-jailbreaks ${BUILD_JOBS:+--jobs "$BUILD_JOBS"} \
 && install -m 0755 target/release/libcpa_jailbreaks.so \
    "/usr/local/share/cliproxy/plugins/jailbreaks-v${JAILBREAKS_VERSION}.so"

# cpa-smart-router: the user's Go c-shared plugin, baked in so the runtime has it even
# though it is not in the plugin store. Pinned commit; bump to track upstream.
FROM golang:1.27-bookworm AS smart-router
ARG SMART_ROUTER_COMMIT=632dc4385e3d1361ad1a8328fe4ca50ef517e8f8
ARG SMART_ROUTER_VERSION=0.5.0
RUN git clone https://github.com/benzntech/cpa-smart-router /src/router \
 && cd /src/router \
 && git checkout "$SMART_ROUTER_COMMIT" \
 && CGO_ENABLED=1 GOOS=linux GOARCH="$(go env GOARCH)" \
    go build -buildmode=c-shared -o /src/router/cpa-smart-router.so .
RUN install -m 0755 /src/router/cpa-smart-router.so \
    "/usr/local/share/cliproxy/plugins/cpa-smart-router-v${SMART_ROUTER_VERSION}.so"

# Runtime stage. The binary links glibc and libstdc++, so a slim Debian base is the
# smallest image that runs it unchanged.
FROM debian:bookworm-slim
RUN apt-get update \
 && apt-get install -y --no-install-recommends ca-certificates \
 && rm -rf /var/lib/apt/lists/* \
 && groupadd --system --gid 10001 cliproxy \
 && useradd --system --uid 10001 --gid 10001 --home-dir /data --shell /usr/sbin/nologin cliproxy \
 && mkdir -p /data \
 && chown cliproxy:cliproxy /data
COPY --from=build /usr/local/bin/cliproxy /usr/local/bin/cliproxy
# Locally built plugins, seeded into the persistent /data volume at startup.
COPY --from=build /usr/local/share/cliproxy/plugins/jailbreaks-v0.1.0.so /usr/local/share/cliproxy/plugins/
COPY --from=smart-router /usr/local/share/cliproxy/plugins/ /usr/local/share/cliproxy/plugins/
COPY entrypoint.sh /usr/local/bin/entrypoint.sh
USER cliproxy
# Config and credentials live in /data; mount a volume there. No VOLUME instruction:
# some hosts, Railway among them, refuse to build a Dockerfile that has one.
WORKDIR /data
EXPOSE 8317
ENTRYPOINT ["/usr/local/bin/entrypoint.sh"]
