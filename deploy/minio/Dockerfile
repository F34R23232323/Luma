# MinIO's public binary registries may be unavailable. Build the pinned upstream
# source so the optional profile remains reproducible. MinIO is AGPL-3.0.
FROM golang:1.26-alpine AS build
ARG MINIO_COMMIT=9e49d5e7a648f00e26f2246f4dc28e6b07f8c84a
RUN --mount=type=secret,id=ca_bundle --mount=type=cache,target=/go/pkg/mod --mount=type=cache,target=/root/.cache/go-build \
    if [ -f /run/secrets/ca_bundle ]; then export SSL_CERT_FILE=/run/secrets/ca_bundle GIT_SSL_CAINFO=/run/secrets/ca_bundle; fi; \
    apk add --no-cache git ca-certificates && \
    git init /src && git -C /src remote add origin https://github.com/minio/minio.git && \
    git -C /src fetch --depth 1 origin "$MINIO_COMMIT" && git -C /src checkout --detach FETCH_HEAD && \
    cd /src && CGO_ENABLED=0 GOMAXPROCS=2 go build -p 2 -trimpath -ldflags='-s -w' -o /minio .
FROM alpine:3.23
RUN --mount=type=secret,id=ca_bundle \
    if [ -f /run/secrets/ca_bundle ]; then export SSL_CERT_FILE=/run/secrets/ca_bundle; fi; \
    apk add --no-cache ca-certificates curl && adduser -D -u 10001 minio && mkdir /data && chown minio /data
COPY --from=build /minio /usr/local/bin/minio
USER minio
EXPOSE 9000 9001
ENTRYPOINT ["minio"]
