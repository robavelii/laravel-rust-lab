//! Podium's benchmark endpoints in plain Axum + sqlx, with no Laravel layer on top.

mod auth;
mod error;
mod program;
mod talks;
mod time;

use std::net::SocketAddr;
use std::time::Duration;

use axum::routing::{get, post};
use axum::{Json, Router};
use mimalloc::MiMalloc;
use serde_json::{Value, json};
use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;

use crate::error::AppError;

#[global_allocator]
static GLOBAL: MiMalloc = MiMalloc;

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
}

#[tokio::main]
async fn main() {
    let database_url = std::env::var("DATABASE_URL").expect("DATABASE_URL must be set");
    let pool_size = env_or("DB_POOL_SIZE", 10u32);
    let addr: SocketAddr = env_or("BIND_ADDR", SocketAddr::from(([0, 0, 0, 0], 8080)));

    let db = PgPoolOptions::new()
        .max_connections(pool_size)
        .acquire_timeout(Duration::from_secs(5))
        .connect(&database_url)
        .await
        .expect("cannot connect to Postgres");

    let listener = tokio::net::TcpListener::bind(addr).await.expect("cannot bind");
    eprintln!("axum twin listening on {addr} (pool size {pool_size})");

    axum::serve(listener, app(AppState { db }))
        .with_graceful_shutdown(shutdown())
        .await
        .expect("server error");
}

fn app(state: AppState) -> Router {
    Router::new()
        .route("/api/ping", get(ping))
        .route("/api/v1/me", get(auth::me))
        .route("/api/v1/conferences/{slug}/program", get(program::index))
        .route("/api/v1/conferences/{slug}/talks", post(talks::store))
        .fallback(async || AppError::NotFound)
        .with_state(state)
}

async fn ping() -> Json<Value> {
    Json(json!({ "ok": true }))
}

fn env_or<T: std::str::FromStr>(key: &str, default: T) -> T {
    match std::env::var(key) {
        Ok(value) => value.parse().unwrap_or_else(|_| panic!("{key} is not valid: {value}")),
        Err(_) => default,
    }
}

async fn shutdown() {
    let ctrl_c = async { tokio::signal::ctrl_c().await.ok() };
    let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()).expect("signal handler");
    tokio::select! {
        _ = ctrl_c => {}
        _ = term.recv() => {}
    }
}
