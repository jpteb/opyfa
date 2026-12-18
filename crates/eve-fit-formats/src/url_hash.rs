//! URL-safe compressed hash sharing (`#fit=...`) with length warning safeguard.

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use eve_dogma_core::FitState;
use flate2::read::DeflateDecoder;
use flate2::write::DeflateEncoder;
use flate2::Compression;
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use thiserror::Error;

/// Safe chat/bookmark URL length threshold from the design document (~1,800-2,000 chars).
pub const DEFAULT_URL_LENGTH_WARN_THRESHOLD: usize = 1800;

#[derive(Debug, Error)]
pub enum ShareHashError {
    #[error("failed to serialize fit for sharing: {0}")]
    Serialize(#[from] serde_json::Error),
    #[error("failed to compress/decompress share payload: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid base64url payload: {0}")]
    Base64(#[from] base64::DecodeError),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShareHashResult {
    /// Fragment string starting with `#fit=...`
    pub hash: String,
    /// Total length of the hash fragment (or full URL if `base_url` was provided).
    pub total_length: usize,
    /// True when the resulting link exceeds `warn_threshold` (~1,800 chars).
    pub is_long_warning: bool,
    pub warn_threshold: usize,
}

/// Encode a `FitState` into `#fit=<base64url(deflate(json))>` and check length safeguard.
pub fn encode_share_hash(
    fit: &FitState,
    base_url_len: usize,
    warn_threshold: Option<usize>,
) -> Result<ShareHashResult, ShareHashError> {
    let json = serde_json::to_vec(fit)?;
    let mut encoder = DeflateEncoder::new(Vec::new(), Compression::best());
    encoder.write_all(&json)?;
    let compressed = encoder.finish()?;
    let encoded = URL_SAFE_NO_PAD.encode(compressed);
    let hash = format!("#fit={encoded}");
    let total_length = base_url_len + hash.len();
    let threshold = warn_threshold.unwrap_or(DEFAULT_URL_LENGTH_WARN_THRESHOLD);

    Ok(ShareHashResult {
        hash,
        total_length,
        is_long_warning: total_length > threshold,
        warn_threshold: threshold,
    })
}

/// Decode a `#fit=...` (or raw encoded string) back into a `FitState`.
pub fn decode_share_hash(input: &str) -> Result<FitState, ShareHashError> {
    let trimmed = input.trim();
    let payload = trimmed
        .strip_prefix("#fit=")
        .or_else(|| trimmed.strip_prefix("fit="))
        .or_else(|| trimmed.split("#fit=").nth(1))
        .unwrap_or(trimmed);

    let compressed = URL_SAFE_NO_PAD.decode(payload)?;
    let mut decoder = DeflateDecoder::new(&compressed[..]);
    let mut json = Vec::new();
    decoder.read_to_end(&mut json)?;
    let fit: FitState = serde_json::from_slice(&json)?;
    Ok(fit)
}
