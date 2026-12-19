# Daily Habit Tracker (Rust · Leptos 0.7 · Axum · SQLx · Neon)

## Setup
1. Install Rust, then: `rustup target add wasm32-unknown-unknown && cargo install cargo-leptos --locked`
2. Neon: create a project at https://neon.tech → Connection Details → copy the connection string (needs `sslmode=require`).
3. `cp .env.example .env` and paste the string into `DATABASE_URL`. Never commit `.env`.
4. `cargo leptos watch` → open http://127.0.0.1:3000. Migrations in `migrations/` run automatically at startup
   (the first run seeds the default habits and categories).

## Deploy
`cargo leptos build --release`, then ship `target/release/habit-tracker` and `target/site/` to a host
(Fly.io, Railway, a VPS). Set `DATABASE_URL`, `LEPTOS_SITE_ROOT=site`, `LEPTOS_SITE_ADDR=0.0.0.0:3000`.

## Usage
Click a cell: done → N/A → cleared. Missing days stay as history; months are never overwritten.
Timezone: set `user_settings.tz_offset_min` (e.g. 420 for UTC+7) to control what "today" means.

## Railway
The included `Dockerfile` builds with the latest stable Rust + cargo-leptos; Railway picks it up automatically
(do not use a plain `cargo build --release`). In the service's Variables, set `DATABASE_URL` to your Neon string.
