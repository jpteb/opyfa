use anyhow::Result;
use opyfa_sync_server::{build_router, init_db, AppState};
use rusqlite::Connection;
use std::env;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};

#[tokio::main]
async fn main() -> Result<()> {
    let port: u16 = env::var("PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(8787);
    let db_path = env::var("OPYFA_SYNC_DB").unwrap_or_else(|_| "opyfa-sync.sqlite".to_string());

    let conn = Connection::open(&db_path)?;
    init_db(&conn)?;

    let state = AppState {
        db: Arc::new(Mutex::new(conn)),
        allow_test_tokens: false,
    };
    let app = build_router(state);
    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    println!("opyfa-sync-server listening on http://{addr} (db: {db_path})");

    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;
    Ok(())
}
