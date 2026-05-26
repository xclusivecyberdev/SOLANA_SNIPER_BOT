# ── Builder ───────────────────────────────────────────────────────────────────
FROM rust:1.81-slim-bookworm AS builder

RUN apt-get update && apt-get install -y --no-install-recommends \
    pkg-config libssl-dev protobuf-compiler && rm -rf /var/lib/apt/lists/*

WORKDIR /build
COPY Cargo.toml Cargo.lock ./
COPY crates/ ./crates/
COPY app/ ./app/

RUN cargo build --release -p app

# ── Runtime ───────────────────────────────────────────────────────────────────
FROM debian:bookworm-slim AS runtime

RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates libssl3 curl && rm -rf /var/lib/apt/lists/*

WORKDIR /app
COPY --from=builder /build/target/release/sniper ./sniper
COPY migrations/ ./migrations/
COPY data/known_ruggers.json ./data/known_ruggers.json

EXPOSE 3030
ENTRYPOINT ["./sniper"]
