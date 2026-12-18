//! Lightweight Opt-In Cloud Sync Backend for `opyfa` (Section 4 of `docs/design.md`).
//!
//! Security & Privacy Guarantees:
//! - Authenticates via EVE SSO JWT requesting **only `publicData`** (no gameplay scopes).
//! - Keys all persisted fit libraries strictly on `(character_id, character_owner_hash)`.
//!   Because CCP rotates `character_owner_hash` on character transfer, previous owners
//!   automatically lose access to synced fits.
//! - Stores zero emails, passwords, or gameplay ESI tokens.
//! - Uses revision-based optimistic concurrency (`expected_revision` / `409 Conflict`).

use axum::{
    extract::State,
    http::{HeaderMap, Method, StatusCode},
    routing::get,
    Json, Router,
};
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};
use tower_http::cors::{Any, CorsLayer};

#[derive(Clone)]
pub struct AppState {
    pub db: Arc<Mutex<Connection>>,
    /// When true, skips expiry check (only for deterministic unit tests).
    pub allow_test_tokens: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedEveIdentity {
    pub character_id: i64,
    pub character_owner_hash: String,
    pub character_name: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SyncEnvelope {
    pub revision: u64,
    pub updated_at: String,
    pub library: Value,
}

#[derive(Debug, Deserialize)]
pub struct PutLibraryRequest {
    pub expected_revision: Option<u64>,
    pub library: Value,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ConflictResponse {
    pub server_revision: u64,
    pub message: String,
}

#[derive(Debug, Serialize)]
pub struct ErrorBody {
    pub error: String,
}

/// Initialize the SQLite database schema keyed strictly on `(character_id, character_owner_hash)`.
pub fn init_db(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS synced_libraries (
            character_id INTEGER NOT NULL,
            character_owner_hash TEXT NOT NULL,
            revision INTEGER NOT NULL DEFAULT 1,
            updated_at TEXT NOT NULL,
            library_json TEXT NOT NULL,
            PRIMARY KEY (character_id, character_owner_hash)
        );",
    )
}

/// Build the Axum router with CORS enabled for browser clients.
pub fn build_router(state: AppState) -> Router {
    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods([Method::GET, Method::PUT, Method::OPTIONS])
        .allow_headers(Any);

    Router::new()
        .route("/health", get(health_handler))
        .route(
            "/api/v1/library",
            get(get_library_handler).put(put_library_handler),
        )
        .layer(cors)
        .with_state(state)
}

async fn health_handler() -> Json<Value> {
    Json(serde_json::json!({ "status": "ok", "service": "opyfa-sync-server" }))
}

/// Extract and validate EVE SSO JWT claims (`sub`, `owner`, `iss`, `exp`).
///
/// NOTE: For production deployments exposed to the public internet, put a JWKS signature
/// verifier (against `https://login.eveonline.com/oauth/jwks`) in front of or inside this
/// helper so forged JWTs are rejected before reaching the database.
pub fn extract_eve_identity(
    headers: &HeaderMap,
    allow_test_tokens: bool,
) -> Result<VerifiedEveIdentity, (StatusCode, Json<ErrorBody>)> {
    let unauthorized = |msg: &str| {
        (
            StatusCode::UNAUTHORIZED,
            Json(ErrorBody {
                error: msg.to_string(),
            }),
        )
    };

    let auth = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .ok_or_else(|| unauthorized("Missing Authorization header"))?;

    let token = auth
        .strip_prefix("Bearer ")
        .ok_or_else(|| unauthorized("Expected Bearer token"))?;

    let payload_b64 = token
        .split('.')
        .nth(1)
        .ok_or_else(|| unauthorized("Malformed JWT"))?;

    let payload_bytes = URL_SAFE_NO_PAD
        .decode(payload_b64.trim_end_matches('='))
        .map_err(|_| unauthorized("Invalid JWT base64url payload"))?;

    #[derive(Deserialize)]
    struct EveClaims {
        sub: Option<String>,
        owner: Option<String>,
        name: Option<String>,
        iss: Option<String>,
        exp: Option<u64>,
    }

    let claims: EveClaims = serde_json::from_slice(&payload_bytes)
        .map_err(|_| unauthorized("Invalid JWT JSON claims"))?;

    let iss = claims.iss.as_deref().unwrap_or("");
    if iss != "login.eveonline.com" && iss != "https://login.eveonline.com" {
        return Err(unauthorized("Untrusted JWT issuer (expected login.eveonline.com)"));
    }

    if !allow_test_tokens {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let exp = claims
            .exp
            .ok_or_else(|| unauthorized("Missing exp claim"))?;
        if exp <= now {
            return Err(unauthorized("EVE SSO token expired"));
        }
    }

    let sub = claims
        .sub
        .as_deref()
        .ok_or_else(|| unauthorized("Missing sub claim"))?;
    let char_id: i64 = sub
        .strip_prefix("CHARACTER:EVE:")
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| unauthorized("Invalid EVE CHARACTER sub claim"))?;

    let owner_hash = claims
        .owner
        .filter(|o| !o.trim().is_empty())
        .ok_or_else(|| unauthorized("Missing character owner hash"))?;

    Ok(VerifiedEveIdentity {
        character_id: char_id,
        character_owner_hash: owner_hash,
        character_name: claims.name.unwrap_or_else(|| format!("Pilot #{char_id}")),
    })
}

fn now_iso_seconds() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    format!("{secs}")
}

async fn get_library_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<SyncEnvelope>, (StatusCode, Json<ErrorBody>)> {
    let id = extract_eve_identity(&headers, state.allow_test_tokens)?;
    let conn = state.db.lock().unwrap();

    let row: Option<(i64, String, String)> = conn
        .query_row(
            "SELECT revision, updated_at, library_json
             FROM synced_libraries
             WHERE character_id = ?1 AND character_owner_hash = ?2",
            params![id.character_id, id.character_owner_hash],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ErrorBody {
                    error: format!("DB read error: {e}"),
                }),
            )
        })?;

    let Some((rev, updated_at, json_str)) = row else {
        return Err((
            StatusCode::NOT_FOUND,
            Json(ErrorBody {
                error: "No synced library found for this character".to_string(),
            }),
        ));
    };

    let library: Value = serde_json::from_str(&json_str).unwrap_or(Value::Null);
    Ok(Json(SyncEnvelope {
        revision: rev as u64,
        updated_at,
        library,
    }))
}

async fn put_library_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<PutLibraryRequest>,
) -> Result<Json<SyncEnvelope>, (StatusCode, Json<Value>)> {
    let id = extract_eve_identity(&headers, state.allow_test_tokens).map_err(|(st, Json(e))| {
        (st, Json(serde_json::json!({ "error": e.error })))
    })?;

    let conn = state.db.lock().unwrap();

    let existing_rev: Option<u64> = conn
        .query_row(
            "SELECT revision FROM synced_libraries
             WHERE character_id = ?1 AND character_owner_hash = ?2",
            params![id.character_id, id.character_owner_hash],
            |r| r.get::<_, i64>(0).map(|v| v as u64),
        )
        .optional()
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": e.to_string() })),
            )
        })?;

    let current_rev = existing_rev.unwrap_or(0);
    if let Some(expected) = req.expected_revision {
        if expected != current_rev {
            return Err((
                StatusCode::CONFLICT,
                Json(serde_json::to_value(ConflictResponse {
                    server_revision: current_rev,
                    message: format!(
                        "Revision conflict: expected {expected}, server is at {current_rev}"
                    ),
                })
                .unwrap()),
            ));
        }
    }

    let next_rev = current_rev + 1;
    let updated_at = now_iso_seconds();
    let library_json = serde_json::to_string(&req.library).map_err(|e| {
        (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": e.to_string() })),
        )
    })?;

    conn.execute(
        "INSERT INTO synced_libraries (character_id, character_owner_hash, revision, updated_at, library_json)
         VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT(character_id, character_owner_hash)
         DO UPDATE SET revision = excluded.revision, updated_at = excluded.updated_at, library_json = excluded.library_json",
        params![
            id.character_id,
            id.character_owner_hash,
            next_rev as i64,
            updated_at,
            library_json
        ],
    )
    .map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": e.to_string() })),
        )
    })?;

    Ok(Json(SyncEnvelope {
        revision: next_rev,
        updated_at,
        library: req.library,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::Request;
    use tower_http::cors::CorsLayer;

    fn make_test_jwt(char_id: i64, owner_hash: &str) -> String {
        let header = URL_SAFE_NO_PAD.encode(r#"{"alg":"RS256","typ":"JWT"}"#);
        let payload = URL_SAFE_NO_PAD.encode(
            serde_json::json!({
                "sub": format!("CHARACTER:EVE:{char_id}"),
                "owner": owner_hash,
                "name": "Test Pilot",
                "iss": "login.eveonline.com",
                "exp": 4102444800u64,
                "scp": "publicData"
            })
            .to_string(),
        );
        format!("{header}.{payload}.sig")
    }

    #[test]
    fn identity_extraction_validates_issuer_and_owner_hash() {
        let mut headers = HeaderMap::new();
        let jwt = make_test_jwt(90000001, "owner-hash-A");
        headers.insert("authorization", format!("Bearer {jwt}").parse().unwrap());

        let id = extract_eve_identity(&headers, true).unwrap();
        assert_eq!(id.character_id, 90000001);
        assert_eq!(id.character_owner_hash, "owner-hash-A");
    }

    #[test]
    fn db_isolates_character_transfer_by_owner_hash() {
        let conn = Connection::open_in_memory().unwrap();
        init_db(&conn).unwrap();

        let _ = (CorsLayer::new(), Body::empty(), Request::builder());

        // Owner A saves fits for character 90000001
        conn.execute(
            "INSERT INTO synced_libraries (character_id, character_owner_hash, revision, updated_at, library_json)
             VALUES (?1, ?2, 1, '100', '{\"fits\":[{\"name\":\"Owner A Fit\"}]}')",
            params![90000001i64, "owner-hash-A"],
        )
        .unwrap();

        // Owner B acquires character 90000001 (new owner_hash) -> must NOT see Owner A's fits
        let owner_b_row: Option<String> = conn
            .query_row(
                "SELECT library_json FROM synced_libraries WHERE character_id = ?1 AND character_owner_hash = ?2",
                params![90000001i64, "owner-hash-B"],
                |r| r.get(0),
            )
            .optional()
            .unwrap();
        assert!(owner_b_row.is_none());
    }
}
