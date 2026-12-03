# syntax=docker/dockerfile:1

# ---- build ----
FROM rust:1-slim-bookworm AS build
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY src ./src
COPY templates ./templates
COPY web ./web
RUN cargo build --release --locked

# ---- runtime ----
FROM debian:bookworm-slim AS runtime
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/*
RUN useradd --system --uid 10001 --create-home bricks
WORKDIR /app
COPY --from=build /app/target/release/bricks /usr/local/bin/bricks
COPY templates ./templates
ENV BRICKS_DATA_DIR=/data
RUN mkdir -p /data && chown -R bricks:bricks /data /app
USER bricks
EXPOSE 8787
VOLUME ["/data"]
HEALTHCHECK --interval=30s --timeout=3s --start-period=5s \
    CMD curl -fsS http://127.0.0.1:8787/healthz || exit 1
ENTRYPOINT ["bricks"]
CMD ["serve", "--bind", "0.0.0.0", "--port", "8787", "--data-dir", "/data"]
