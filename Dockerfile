FROM rust:1-slim-bookworm AS api-toolchain
RUN --mount=type=secret,id=ca_bundle \
    if [ -f /run/secrets/ca_bundle ]; then export CARGO_HTTP_CAINFO=/run/secrets/ca_bundle SSL_CERT_FILE=/run/secrets/ca_bundle CURL_CA_BUNDLE=/run/secrets/ca_bundle; fi; \
    apt-get update && apt-get install -y --no-install-recommends pkg-config libssl-dev && rm -rf /var/lib/apt/lists/* && RUSTUP_USE_CURL=1 rustup component add rustfmt

FROM api-toolchain AS api-build
# A read-only source mount avoids copying the entire Rust toolchain into an
# intermediate COPY layer on Docker's vfs storage driver. Checked source remains
# exportable through source-checks, while Cargo artifacts use the shared cache.
RUN --mount=type=bind,source=api,target=/source,readonly --mount=type=cache,target=/usr/local/cargo/registry --mount=type=cache,target=/build/target --mount=type=secret,id=ca_bundle \
    if [ -f /run/secrets/ca_bundle ]; then export CARGO_HTTP_CAINFO=/run/secrets/ca_bundle SSL_CERT_FILE=/run/secrets/ca_bundle CURL_CA_BUNDLE=/run/secrets/ca_bundle; fi; \
    cp -a /source/. /build/ && cd /build && cargo fmt --all -- --check && cargo build --release --locked && cargo test --release --locked && cp target/release/luma-api /build/luma-api

FROM debian:bookworm-slim AS api
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl libssl3 tesseract-ocr ffmpeg && rm -rf /var/lib/apt/lists/* && useradd --uid 10001 --create-home luma && mkdir -p /data && chown luma:luma /data
COPY --from=api-build /build/luma-api /usr/local/bin/luma-api
USER luma
ENV DATA_DIR=/data
EXPOSE 8080
ENTRYPOINT ["luma-api"]

FROM node:24-bookworm-slim AS web-build
WORKDIR /app
COPY web/package*.json ./
RUN --mount=type=secret,id=ca_bundle \
    if [ -f /run/secrets/ca_bundle ]; then export NODE_EXTRA_CA_CERTS=/run/secrets/ca_bundle; fi; npm ci --no-audit --no-fund
COPY web/ ./
RUN npm run check && npm run build

FROM node:24-bookworm-slim AS web
WORKDIR /app
ENV NODE_ENV=production HOST=0.0.0.0 PORT=3000 BODY_SIZE_LIMIT=22M
COPY --from=web-build --chown=node:node /app/build ./build
COPY --from=web-build --chown=node:node /app/package*.json ./
RUN --mount=type=secret,id=ca_bundle \
    if [ -f /run/secrets/ca_bundle ]; then export NODE_EXTRA_CA_CERTS=/run/secrets/ca_bundle; fi; npm ci --omit=dev --no-audit --no-fund
USER node
EXPOSE 3000
CMD ["node","build"]

FROM scratch AS source-checks
COPY --from=api-build /build/src /src
COPY --from=api-build /build/Cargo.lock /Cargo.lock
