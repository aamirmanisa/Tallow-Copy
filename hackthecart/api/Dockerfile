# Build stage — full HackTheCart workspace
FROM rust:1.82-slim AS builder

RUN apt-get update && apt-get install -y pkg-config libssl-dev && rm -rf /var/lib/apt/lists/*

WORKDIR /app
# Copy workspace manifests
COPY Cargo.toml Cargo.lock ./
COPY api/ ./api/
COPY storage/ ./storage/
COPY mailer/ ./mailer/
COPY ocr/ ./ocr/
COPY core/ ./core/
COPY jobs/ ./jobs/
COPY fastembed/ ./fastembed/

RUN cd api && cargo build --release

# Runtime stage
FROM debian:bookworm-slim

RUN apt-get update && apt-get install -y ca-certificates libssl3 curl && rm -rf /var/lib/apt/lists/*
RUN groupadd -g 1000 hackthecart && useradd -u 1000 -g hackthecart -s /bin/bash hackthecart

WORKDIR /app
COPY --from=builder /app/target/release/hackthecart-api /usr/local/bin/
USER hackthecart

EXPOSE 8080
ENV RUST_LOG=info HACKTHECART_API_ADDR=0.0.0.0:8080

HEALTHCHECK --interval=30s --timeout=3s --start-period=30s \
    CMD curl -f http://localhost:8080/health || exit 1

CMD ["hackthecart-api"]
