CREATE TABLE IF NOT EXISTS account_monitors (
    id TEXT PRIMARY KEY,
    investigation_id TEXT NOT NULL,
    account_id TEXT NOT NULL,
    platform TEXT NOT NULL,
    handle TEXT NOT NULL,
    interval_minutes INTEGER NOT NULL DEFAULT 30,
    enabled INTEGER NOT NULL DEFAULT 1,
    last_checked_at TEXT,
    last_snapshot_json TEXT,
    last_diff_json TEXT,
    last_status TEXT NOT NULL DEFAULT 'idle',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE UNIQUE INDEX IF NOT EXISTS idx_account_monitors_inv_acc
    ON account_monitors(investigation_id, account_id);

CREATE TABLE IF NOT EXISTS monitor_check_history (
    id TEXT PRIMARY KEY,
    monitor_id TEXT NOT NULL REFERENCES account_monitors(id) ON DELETE CASCADE,
    checked_at TEXT NOT NULL,
    status TEXT NOT NULL,
    diff_json TEXT NOT NULL,
    snapshot_json TEXT
);

CREATE INDEX IF NOT EXISTS idx_monitor_check_history_monitor_time
    ON monitor_check_history(monitor_id, checked_at DESC);
