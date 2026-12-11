# Microservicio de soporte (bot público de la landing).
# Se construye desde el contexto ../soporte, igual que el backend.
FROM rust:1 AS build
WORKDIR /app

COPY Cargo.toml Cargo.lock ./
COPY src ./src
RUN cargo build --release --locked

FROM debian:bookworm-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /app
COPY --from=build /app/target/release/nexa-soporte /usr/local/bin/nexa-soporte
COPY corpus ./corpus

ENV PORT=8081 \
    SUPPORT_CORPUS_DIR=/app/corpus \
    RUST_LOG=info

EXPOSE 8081
USER 10001:10001

HEALTHCHECK --interval=30s --timeout=5s --start-period=10s --retries=3 \
    CMD curl -fsS http://localhost:8081/v1/health || exit 1

CMD ["nexa-soporte"]
