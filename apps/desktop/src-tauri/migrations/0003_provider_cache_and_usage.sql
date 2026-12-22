CREATE TABLE IF NOT EXISTS provider_response_cache (
    cache_key TEXT PRIMARY KEY,
    provider TEXT NOT NULL,
    platform TEXT NOT NULL,
    endpoint TEXT NOT NULL,
    payload_json TEXT NOT NULL,
    fetched_at TEXT NOT NULL,
    expires_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_provider_response_cache_expires
    ON provider_response_cache (expires_at);

CREATE TABLE IF NOT EXISTS provider_request_log (
    id TEXT PRIMARY KEY,
    provider TEXT NOT NULL,
    platform TEXT NOT NULL,
    endpoint TEXT NOT NULL,
    target_handle TEXT,
    cache_hit INTEGER NOT NULL DEFAULT 0,
    http_status INTEGER,
    items_returned INTEGER NOT NULL DEFAULT 0,
    estimated_cost_usd REAL NOT NULL DEFAULT 0.0,
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_provider_request_log_created_at
    ON provider_request_log (created_at DESC);
