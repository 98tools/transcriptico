mod api;
mod audio;
mod auth;
mod config;
mod engine;
mod models;
mod paths;
mod state;

use crate::paths::{bind_addr, data_dir};
use crate::state::{spawn_downloads, AppState};
use std::fs;

#[tokio::main]
async fn main() {
    fs::create_dir_all(data_dir()).expect("data dir");
    let state = AppState::new();
    if !state.config().setup_needed() {
        spawn_downloads(state.clone());
    }
    let bind = bind_addr();
    let listener = tokio::net::TcpListener::bind(&bind)
        .await
        .unwrap_or_else(|e| panic!("bind {bind}: {e}"));
    println!("transcriptico Server");
    println!("admin  http://127.0.0.1:{}/", bind.rsplit(':').next().unwrap_or("9853"));
    println!("api    http://127.0.0.1:{}/ms/transcriptico-server/health", bind.rsplit(':').next().unwrap_or("9853"));
    axum::serve(listener, api::router(state))
        .await
        .expect("server");
}
