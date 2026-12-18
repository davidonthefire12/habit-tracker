use sqlx::PgPool;
use std::sync::OnceLock;
use leptos::prelude::ServerFnError;

pub static POOL: OnceLock<PgPool> = OnceLock::new();
pub fn pool() -> &'static PgPool { POOL.get().expect("db pool not initialised") }
pub fn e<E: std::fmt::Display>(x: E) -> ServerFnError { ServerFnError::new(x.to_string()) }
