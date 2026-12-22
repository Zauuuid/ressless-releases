use rusqlite::params;
use serde::{Deserialize, Serialize};

use crate::domain::DomainError;
use crate::infrastructure::database::Database;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProviderRequestLogDto {
    pub id: String,
    pub provider: String,
    pub platform: String,
    pub endpoint: String,
    pub target_handle: Option<String>,
    pub cache_hit: bool,
    pub http_status: Option<i64>,
    pub items_returned: i64,
    pub estimated_cost_usd: f64,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProviderUsageSummaryDto {
    pub total_live_requests: i64,
    pub total_cache_hits: i64,
    pub requests_saved_by_cache: i64,
    pub total_items_fetched: i64,
    pub estimated_local_spend_usd: f64,
    pub cache_entries_count: i64,
    pub recent_logs: Vec<ProviderRequestLogDto>,
}

impl Database {
    pub fn get_cached_provider_payload(
        &self,
        cache_key: &str,
        now_rfc3339: &str,
    ) -> Result<Option<String>, DomainError> {
        let conn = self.lock_conn()?;
        let mut stmt = conn
            .prepare(
                "SELECT payload_json FROM provider_response_cache WHERE cache_key = ?1 AND expires_at > ?2",
            )
            .map_err(|_| DomainError::StorageFailure)?;
        let mut rows = stmt
            .query(params![cache_key, now_rfc3339])
            .map_err(|_| DomainError::StorageFailure)?;
        if let Some(row) = rows.next().map_err(|_| DomainError::StorageFailure)? {
            let payload: String = row.get(0).map_err(|_| DomainError::StorageFailure)?;
            return Ok(Some(payload));
        }
        Ok(None)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn put_cached_provider_payload(
        &self,
        cache_key: &str,
        provider: &str,
        platform: &str,
        endpoint: &str,
        payload_json: &str,
        fetched_at: &str,
        expires_at: &str,
    ) -> Result<(), DomainError> {
        let conn = self.lock_conn()?;
        conn.execute(
            "INSERT INTO provider_response_cache (cache_key, provider, platform, endpoint, payload_json, fetched_at, expires_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT(cache_key) DO UPDATE SET
                provider = excluded.provider,
                platform = excluded.platform,
                endpoint = excluded.endpoint,
                payload_json = excluded.payload_json,
                fetched_at = excluded.fetched_at,
                expires_at = excluded.expires_at",
            params![
                cache_key,
                provider,
                platform,
                endpoint,
                payload_json,
                fetched_at,
                expires_at
            ],
        )
        .map_err(|_| DomainError::StorageFailure)?;
        Ok(())
    }

    pub fn clear_provider_cache(&self) -> Result<usize, DomainError> {
        let conn = self.lock_conn()?;
        let cleared_cache = conn
            .execute("DELETE FROM provider_response_cache", [])
            .map_err(|_| DomainError::StorageFailure)?;
        let cleared_logs = conn
            .execute("DELETE FROM provider_request_log", [])
            .map_err(|_| DomainError::StorageFailure)?;
        Ok(cleared_cache + cleared_logs)
    }

    pub fn record_provider_request(
        &self,
        entry: &ProviderRequestLogDto,
    ) -> Result<(), DomainError> {
        let conn = self.lock_conn()?;
        conn.execute(
            "INSERT INTO provider_request_log (id, provider, platform, endpoint, target_handle, cache_hit, http_status, items_returned, estimated_cost_usd, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                entry.id,
                entry.provider,
                entry.platform,
                entry.endpoint,
                entry.target_handle,
                if entry.cache_hit { 1_i64 } else { 0_i64 },
                entry.http_status,
                entry.items_returned,
                entry.estimated_cost_usd,
                entry.created_at
            ],
        )
        .map_err(|_| DomainError::StorageFailure)?;
        Ok(())
    }

    pub fn get_provider_usage_summary(
        &self,
        recent_limit: usize,
    ) -> Result<ProviderUsageSummaryDto, DomainError> {
        let conn = self.lock_conn()?;
        let (total_live_requests, total_cache_hits, total_items_fetched, estimated_local_spend_usd): (
            i64,
            i64,
            i64,
            f64,
        ) = conn
            .query_row(
                "SELECT
                    COALESCE(SUM(CASE WHEN cache_hit = 0 THEN 1 ELSE 0 END), 0),
                    COALESCE(SUM(CASE WHEN cache_hit = 1 THEN 1 ELSE 0 END), 0),
                    COALESCE(SUM(items_returned), 0),
                    COALESCE(SUM(CASE WHEN cache_hit = 0 THEN estimated_cost_usd ELSE 0.0 END), 0.0)
                 FROM provider_request_log",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )
            .map_err(|_| DomainError::StorageFailure)?;

        let cache_entries_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM provider_response_cache", [], |row| {
                row.get(0)
            })
            .map_err(|_| DomainError::StorageFailure)?;

        let mut stmt = conn
            .prepare(
                "SELECT id, provider, platform, endpoint, target_handle, cache_hit, http_status, items_returned, estimated_cost_usd, created_at
                 FROM provider_request_log
                 ORDER BY created_at DESC
                 LIMIT ?1",
            )
            .map_err(|_| DomainError::StorageFailure)?;

        let rows = stmt
            .query_map(params![recent_limit as i64], |row| {
                let hit_int: i64 = row.get(5)?;
                Ok(ProviderRequestLogDto {
                    id: row.get(0)?,
                    provider: row.get(1)?,
                    platform: row.get(2)?,
                    endpoint: row.get(3)?,
                    target_handle: row.get(4)?,
                    cache_hit: hit_int != 0,
                    http_status: row.get(6)?,
                    items_returned: row.get(7)?,
                    estimated_cost_usd: row.get(8)?,
                    created_at: row.get(9)?,
                })
            })
            .map_err(|_| DomainError::StorageFailure)?;

        let mut recent_logs = Vec::new();
        for item in rows {
            recent_logs.push(item.map_err(|_| DomainError::StorageFailure)?);
        }

        Ok(ProviderUsageSummaryDto {
            total_live_requests,
            total_cache_hits,
            requests_saved_by_cache: total_cache_hits,
            total_items_fetched,
            estimated_local_spend_usd,
            cache_entries_count,
            recent_logs,
        })
    }
}
