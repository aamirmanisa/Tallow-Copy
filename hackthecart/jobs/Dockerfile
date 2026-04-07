# Build stage
FROM rust:1.82-slim AS builder

RUN apt-get update && apt-get install -y pkg-config libssl-dev && rm -rf /var/lib/apt/lists/*

WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY src/ ./src/

RUN cargo build --release

# Runtime stage
FROM debian:bookworm-slim

RUN apt-get update && apt-get install -y ca-certificates libssl3 curl && rm -rf /var/lib/apt/lists/*
RUN groupadd -g 1000 hackthecart && useradd -u 1000 -g hackthecart -s /bin/bash hackthecart

WORKDIR /app
COPY --from=builder /app/target/release/hackthecart-jobs /usr/local/bin/
USER hackthecart

ENV RUST_LOG=info

CMD ["hackthecart-jobs", "run"]
