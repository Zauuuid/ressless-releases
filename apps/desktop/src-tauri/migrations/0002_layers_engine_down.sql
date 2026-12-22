-- Safe rollback for LAYERS engine schema (v2 -> v1).
-- Drops only v2 tables and indexes; leaves all v1 tables intact.

DROP INDEX IF EXISTS idx_annotations_inv_priority;
DROP INDEX IF EXISTS idx_paths_inv_kind_hops;
DROP INDEX IF EXISTS idx_provenance_inv_account;
DROP INDEX IF EXISTS idx_sides_inv_account;
DROP INDEX IF EXISTS idx_sides_inv_side_score;

DROP TABLE IF EXISTS investigation_budgets;
DROP TABLE IF EXISTS account_annotations;
DROP TABLE IF EXISTS independent_path_group_members;
DROP TABLE IF EXISTS independent_path_groups;
DROP TABLE IF EXISTS connection_paths;
DROP TABLE IF EXISTS discovery_provenance;
DROP TABLE IF EXISTS investigation_account_sides;
DROP TABLE IF EXISTS investigation_identities;
