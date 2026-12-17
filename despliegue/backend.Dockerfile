# Backend Rust. Contexto de build: ../backend
FROM rust:1-bookworm AS build
WORKDIR /src
# Opcional: poner 2 si el build muere por memoria (ver LEEME.md). Vacio = automatico.
ARG CARGO_BUILD_JOBS
ENV CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS}
COPY . .
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    cargo build --release --locked && cp target/release/nexa-backend /nexa-backend

FROM debian:bookworm-slim
RUN apt-get update \
 && apt-get install -y --no-install-recommends ca-certificates libssl3 openssl curl \
 && rm -rf /var/lib/apt/lists/* \
 && useradd --system --no-create-home nexa \
 && mkdir -p /var/lib/nexa/fiscal \
 && chown nexa:nexa /var/lib/nexa/fiscal
COPY --from=build /nexa-backend /usr/local/bin/nexa-backend
USER nexa
ENV PORT=8080
EXPOSE 8080
CMD ["nexa-backend"]
