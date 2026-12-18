FROM rust:1.85-slim AS builder
WORKDIR /app
COPY Cargo.toml ./
COPY crates ./crates
RUN cargo build --release -p opyfa-sync-server

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y ca-certificates && rm -rf /var/lib/apt/lists/*
COPY --from=builder /app/target/release/opyfa-sync-server /usr/local/bin/opyfa-sync-server
ENV PORT=8787
ENV OPYFA_SYNC_DB=/data/opyfa-sync.sqlite
EXPOSE 8787
CMD ["opyfa-sync-server"]
