# ---- build ----
FROM rust:1-bookworm AS builder
RUN rustup target add wasm32-unknown-unknown
RUN wget -q https://github.com/cargo-bins/cargo-binstall/releases/latest/download/cargo-binstall-x86_64-unknown-linux-musl.tgz \
 && tar -xzf cargo-binstall-x86_64-unknown-linux-musl.tgz && mv cargo-binstall /usr/local/cargo/bin/ \
 && cargo binstall cargo-leptos -y
WORKDIR /app
COPY . .
RUN cargo leptos build --release

# ---- run ----
FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates && rm -rf /var/lib/apt/lists/*
WORKDIR /app
COPY --from=builder /app/target/release/habit-tracker /app/habit-tracker
COPY --from=builder /app/target/site /app/site
ENV LEPTOS_OUTPUT_NAME=habit-tracker LEPTOS_SITE_ROOT=site LEPTOS_SITE_PKG_DIR=pkg LEPTOS_ENV=PROD
# Railway injects $PORT
CMD ["sh", "-c", "LEPTOS_SITE_ADDR=0.0.0.0:${PORT:-3000} ./habit-tracker"]
