-- Cloudflare D1 schema for opyfa opt-in cloud sync.
-- Keyed strictly on (character_id, character_owner_hash) so EVE character transfers
-- automatically invalidate prior owners' access.

CREATE TABLE IF NOT EXISTS synced_libraries (
  character_id INTEGER NOT NULL,
  character_owner_hash TEXT NOT NULL,
  revision INTEGER NOT NULL DEFAULT 1,
  updated_at TEXT NOT NULL,
  library_json TEXT NOT NULL,
  PRIMARY KEY (character_id, character_owner_hash)
);
