-- Ressless LAYERS engine schema (v2)
-- Extends v1 without modifying any of the 17 existing tables.

CREATE TABLE IF NOT EXISTS investigation_identities (
    id TEXT PRIMARY KEY NOT NULL,
    investigation_id TEXT NOT NULL REFERENCES investigations(id) ON DELETE CASCADE,
    role TEXT NOT NULL CHECK (role IN ('target', 'investigator')),
    account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    created_at TEXT NOT NULL,
    UNIQUE (investigation_id, role)
);

-- Independent expansion state and analytical priority per side (target / investigator).
-- Freshness is tracked strictly at the Evidence/Observation level, never as a single account flag.
CREATE TABLE IF NOT EXISTS investigation_account_sides (
    id TEXT PRIMARY KEY NOT NULL,
    investigation_id TEXT NOT NULL REFERENCES investigations(id) ON DELETE CASCADE,
    account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    side TEXT NOT NULL CHECK (side IN ('target', 'investigator')),
    min_depth INTEGER NOT NULL CHECK (min_depth >= 0),
    expansion_status TEXT NOT NULL DEFAULT 'discovered'
        CHECK (expansion_status IN (
            'discovered', 'queued', 'analyzing', 'expanded',
            'partial', 'failed', 'restricted', 'excluded'
        )),
    analytical_score INTEGER NOT NULL DEFAULT 0,
    analytical_reasons_json TEXT NOT NULL DEFAULT '[]',
    last_error_code TEXT,
    discovered_at TEXT NOT NULL,
    expanded_at TEXT,
    updated_at TEXT NOT NULL,
    UNIQUE (investigation_id, account_id, side)
);

-- NULL-safe multi-branch provenance log via deterministic non-NULL provenance_key.
CREATE TABLE IF NOT EXISTS discovery_provenance (
    id TEXT PRIMARY KEY NOT NULL,
    investigation_id TEXT NOT NULL REFERENCES investigations(id) ON DELETE CASCADE,
    provenance_key TEXT NOT NULL,
    account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    side TEXT NOT NULL CHECK (side IN ('target', 'investigator')),
    parent_account_id TEXT REFERENCES accounts(id) ON DELETE SET NULL,
    relationship_id TEXT REFERENCES relationships(id) ON DELETE SET NULL,
    layer_depth INTEGER NOT NULL CHECK (layer_depth >= 0),
    source TEXT NOT NULL,
    observed_at TEXT NOT NULL,
    created_at TEXT NOT NULL,
    UNIQUE (investigation_id, provenance_key)
);

-- Discovered paths strictly separated by path_kind (directed vs undirected_proximity).
CREATE TABLE IF NOT EXISTS connection_paths (
    id TEXT PRIMARY KEY NOT NULL,
    investigation_id TEXT NOT NULL REFERENCES investigations(id) ON DELETE CASCADE,
    path_kind TEXT NOT NULL CHECK (path_kind IN ('directed', 'undirected_proximity')),
    path_hash TEXT NOT NULL,
    hop_count INTEGER NOT NULL CHECK (hop_count >= 1),
    nodes_json TEXT NOT NULL,
    edges_json TEXT NOT NULL,
    verification_status TEXT NOT NULL
        CHECK (verification_status IN (
            'verified_current', 'stale_evidence', 'partial_evidence'
        )),
    discovered_at TEXT NOT NULL,
    UNIQUE (investigation_id, path_hash)
);

-- Vertex-disjoint independent path groups computed across discovered paths.
CREATE TABLE IF NOT EXISTS independent_path_groups (
    id TEXT PRIMARY KEY NOT NULL,
    investigation_id TEXT NOT NULL REFERENCES investigations(id) ON DELETE CASCADE,
    path_kind TEXT NOT NULL CHECK (path_kind IN ('directed', 'undirected_proximity')),
    group_rank INTEGER NOT NULL,
    path_count INTEGER NOT NULL CHECK (path_count >= 1),
    computed_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS independent_path_group_members (
    group_id TEXT NOT NULL REFERENCES independent_path_groups(id) ON DELETE CASCADE,
    path_id TEXT NOT NULL REFERENCES connection_paths(id) ON DELETE CASCADE,
    PRIMARY KEY (group_id, path_id)
);

-- User annotations & manual priority (strictly separate from analytical_score).
CREATE TABLE IF NOT EXISTS account_annotations (
    id TEXT PRIMARY KEY NOT NULL,
    investigation_id TEXT NOT NULL REFERENCES investigations(id) ON DELETE CASCADE,
    account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    note TEXT,
    tags_json TEXT NOT NULL DEFAULT '[]',
    user_priority INTEGER NOT NULL DEFAULT 0 CHECK (user_priority IN (-1, 0, 1)),
    is_excluded INTEGER NOT NULL DEFAULT 0 CHECK (is_excluded IN (0, 1)),
    updated_at TEXT NOT NULL,
    UNIQUE (investigation_id, account_id)
);

CREATE TABLE IF NOT EXISTS investigation_budgets (
    investigation_id TEXT PRIMARY KEY NOT NULL REFERENCES investigations(id) ON DELETE CASCADE,
    max_target_depth INTEGER NOT NULL DEFAULT 4 CHECK (max_target_depth >= 1),
    max_investigator_depth INTEGER NOT NULL DEFAULT 3 CHECK (max_investigator_depth >= 1),
    max_accounts INTEGER NOT NULL DEFAULT 1000 CHECK (max_accounts >= 1),
    max_expansions INTEGER NOT NULL DEFAULT 200 CHECK (max_expansions >= 1),
    max_requests INTEGER NOT NULL DEFAULT 500 CHECK (max_requests >= 1),
    desired_path_count INTEGER NOT NULL DEFAULT 5 CHECK (desired_path_count >= 1),
    stop_on_first_path INTEGER NOT NULL DEFAULT 0 CHECK (stop_on_first_path IN (0, 1)),
    mode TEXT NOT NULL DEFAULT 'assisted' CHECK (mode IN ('manual', 'assisted')),
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_sides_inv_side_score
    ON investigation_account_sides(investigation_id, side, expansion_status, analytical_score DESC);

CREATE INDEX IF NOT EXISTS idx_sides_inv_account
    ON investigation_account_sides(investigation_id, account_id);

CREATE INDEX IF NOT EXISTS idx_provenance_inv_account
    ON discovery_provenance(investigation_id, account_id, side, layer_depth);

CREATE INDEX IF NOT EXISTS idx_paths_inv_kind_hops
    ON connection_paths(investigation_id, path_kind, hop_count ASC);

CREATE INDEX IF NOT EXISTS idx_annotations_inv_priority
    ON account_annotations(investigation_id, user_priority DESC, is_excluded);
