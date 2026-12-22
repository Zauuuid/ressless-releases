-- Ressless initial SQLite schema (v1)
-- Implements the 17 canonical entities from DATA_MODEL.md.

CREATE TABLE IF NOT EXISTS investigations (
    id TEXT PRIMARY KEY NOT NULL,
    title TEXT NOT NULL,
    description TEXT,
    status TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'archived', 'pending_deletion')),
    retention_days INTEGER,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS subjects (
    id TEXT PRIMARY KEY NOT NULL,
    investigation_id TEXT NOT NULL REFERENCES investigations(id) ON DELETE CASCADE,
    display_label TEXT NOT NULL,
    notes TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS accounts (
    id TEXT PRIMARY KEY NOT NULL,
    platform TEXT NOT NULL,
    platform_account_id TEXT,
    canonical_key TEXT NOT NULL UNIQUE,
    primary_handle TEXT,
    display_name TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS subject_account_links (
    id TEXT PRIMARY KEY NOT NULL,
    subject_id TEXT NOT NULL REFERENCES subjects(id) ON DELETE CASCADE,
    account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    link_type TEXT NOT NULL,
    confidence TEXT NOT NULL,
    provenance TEXT NOT NULL,
    review_status TEXT NOT NULL DEFAULT 'unreviewed' CHECK (review_status IN ('unreviewed', 'confirmed', 'rejected')),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    UNIQUE (subject_id, account_id, link_type)
);

CREATE TABLE IF NOT EXISTS account_aliases (
    id TEXT PRIMARY KEY NOT NULL,
    account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    handle TEXT NOT NULL,
    observed_from TEXT NOT NULL,
    observed_until TEXT,
    source TEXT NOT NULL,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS relationships (
    id TEXT PRIMARY KEY NOT NULL,
    source_account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    target_account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    relationship_type TEXT NOT NULL,
    direction TEXT NOT NULL CHECK (direction IN ('directed', 'undirected')),
    canonical_key TEXT NOT NULL UNIQUE,
    first_seen_at TEXT NOT NULL,
    last_seen_at TEXT,
    last_checked_at TEXT,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS exploration_runs (
    id TEXT PRIMARY KEY NOT NULL,
    investigation_id TEXT NOT NULL REFERENCES investigations(id) ON DELETE CASCADE,
    root_account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE RESTRICT,
    mode TEXT NOT NULL CHECK (mode IN ('instant', 'refresh', 'full_recheck')),
    max_depth INTEGER NOT NULL,
    max_accounts INTEGER NOT NULL,
    max_edges INTEGER NOT NULL,
    requested_fields_json TEXT NOT NULL,
    budgets_json TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'running', 'paused', 'completed', 'cancelled', 'failed')),
    started_at TEXT,
    ended_at TEXT,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS exploration_run_members (
    id TEXT PRIMARY KEY NOT NULL,
    run_id TEXT NOT NULL REFERENCES exploration_runs(id) ON DELETE CASCADE,
    entity_type TEXT NOT NULL CHECK (entity_type IN ('account', 'relationship')),
    entity_id TEXT NOT NULL,
    discovered_depth INTEGER NOT NULL,
    inclusion_reason TEXT NOT NULL,
    created_at TEXT NOT NULL,
    UNIQUE (run_id, entity_type, entity_id)
);

CREATE TABLE IF NOT EXISTS relationship_observations (
    id TEXT PRIMARY KEY NOT NULL,
    relationship_id TEXT NOT NULL REFERENCES relationships(id) ON DELETE CASCADE,
    run_id TEXT REFERENCES exploration_runs(id) ON DELETE SET NULL,
    source TEXT NOT NULL,
    authorization_scope TEXT NOT NULL,
    observation_state TEXT NOT NULL CHECK (observation_state IN ('observed_present', 'observed_absent_complete_scan', 'unavailable', 'not_authorized', 'unverified')),
    scan_completeness TEXT NOT NULL CHECK (scan_completeness IN ('complete', 'partial', 'failed')),
    observed_at TEXT NOT NULL,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS account_observations (
    id TEXT PRIMARY KEY NOT NULL,
    account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    run_id TEXT REFERENCES exploration_runs(id) ON DELETE SET NULL,
    field_name TEXT NOT NULL,
    field_value_json TEXT,
    source TEXT NOT NULL,
    authorization_scope TEXT NOT NULL,
    observation_state TEXT NOT NULL CHECK (observation_state IN ('observed_present', 'observed_absent_complete_scan', 'unavailable', 'not_authorized', 'unverified')),
    scan_completeness TEXT NOT NULL CHECK (scan_completeness IN ('complete', 'partial', 'failed')),
    freshness_policy TEXT NOT NULL,
    observed_at TEXT NOT NULL,
    last_checked_at TEXT NOT NULL,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS collection_jobs (
    id TEXT PRIMARY KEY NOT NULL,
    run_id TEXT NOT NULL REFERENCES exploration_runs(id) ON DELETE CASCADE,
    idempotency_key TEXT NOT NULL UNIQUE,
    job_type TEXT NOT NULL,
    payload_json TEXT NOT NULL,
    state TEXT NOT NULL DEFAULT 'queued' CHECK (state IN ('queued', 'running', 'paused', 'completed', 'failed', 'cancelled')),
    attempt_count INTEGER NOT NULL DEFAULT 0,
    max_attempts INTEGER NOT NULL,
    next_eligible_at TEXT NOT NULL,
    last_error_code TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS connector_capabilities (
    id TEXT PRIMARY KEY NOT NULL,
    connector_id TEXT NOT NULL,
    version TEXT NOT NULL,
    capabilities_json TEXT NOT NULL,
    verified_at TEXT NOT NULL,
    source_doc_url TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    UNIQUE (connector_id, version)
);

CREATE TABLE IF NOT EXISTS snapshots (
    id TEXT PRIMARY KEY NOT NULL,
    investigation_id TEXT NOT NULL REFERENCES investigations(id) ON DELETE CASCADE,
    run_id TEXT REFERENCES exploration_runs(id) ON DELETE SET NULL,
    schema_version TEXT NOT NULL,
    source_reference TEXT NOT NULL,
    summary_json TEXT NOT NULL,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS evidence_items (
    id TEXT PRIMARY KEY NOT NULL,
    investigation_id TEXT NOT NULL REFERENCES investigations(id) ON DELETE CASCADE,
    snapshot_id TEXT REFERENCES snapshots(id) ON DELETE SET NULL,
    item_type TEXT NOT NULL,
    content_hash TEXT NOT NULL,
    source_uri TEXT,
    custody_notes TEXT,
    observed_at TEXT NOT NULL,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS audit_events (
    id TEXT PRIMARY KEY NOT NULL,
    actor TEXT NOT NULL,
    action TEXT NOT NULL,
    target_type TEXT NOT NULL,
    target_id TEXT NOT NULL,
    details_json TEXT NOT NULL,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS archives (
    id TEXT PRIMARY KEY NOT NULL,
    investigation_id TEXT NOT NULL REFERENCES investigations(id) ON DELETE CASCADE,
    file_path TEXT NOT NULL,
    format_version TEXT NOT NULL,
    checksum TEXT NOT NULL,
    manifest_json TEXT NOT NULL,
    restore_status TEXT NOT NULL DEFAULT 'created' CHECK (restore_status IN ('created', 'verified', 'restored', 'corrupted')),
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS app_settings (
    key TEXT PRIMARY KEY NOT NULL,
    value_json TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

-- Indexes for canonical lookups, observations, runs, jobs, and audit trail
CREATE UNIQUE INDEX IF NOT EXISTS idx_accounts_platform_id
    ON accounts(platform, platform_account_id)
    WHERE platform_account_id IS NOT NULL;

CREATE INDEX IF NOT EXISTS idx_accounts_platform_handle
    ON accounts(platform, primary_handle);

CREATE INDEX IF NOT EXISTS idx_relationships_source_type
    ON relationships(source_account_id, relationship_type);

CREATE INDEX IF NOT EXISTS idx_relationships_target_type
    ON relationships(target_account_id, relationship_type);

CREATE INDEX IF NOT EXISTS idx_rel_obs_rel_time
    ON relationship_observations(relationship_id, observed_at DESC);

CREATE INDEX IF NOT EXISTS idx_rel_obs_run_id
    ON relationship_observations(run_id);

CREATE INDEX IF NOT EXISTS idx_acc_obs_acc_field_time
    ON account_observations(account_id, field_name, observed_at DESC);

CREATE INDEX IF NOT EXISTS idx_acc_obs_run_id
    ON account_observations(run_id);

CREATE INDEX IF NOT EXISTS idx_run_members_run_depth_entity
    ON exploration_run_members(run_id, discovered_depth, entity_id);

CREATE INDEX IF NOT EXISTS idx_jobs_state_eligible
    ON collection_jobs(state, next_eligible_at);

CREATE INDEX IF NOT EXISTS idx_jobs_run_id
    ON collection_jobs(run_id);

CREATE INDEX IF NOT EXISTS idx_audit_events_time
    ON audit_events(created_at DESC);

CREATE INDEX IF NOT EXISTS idx_audit_events_target
    ON audit_events(target_type, target_id);
