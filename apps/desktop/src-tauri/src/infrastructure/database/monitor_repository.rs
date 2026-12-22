use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::domain::DomainError;
use crate::infrastructure::connectors::live_provider::AccountProfileSnapshot;
use crate::infrastructure::database::Database;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MonitorDiffDto {
    pub has_changes: bool,
    pub biography_changed: bool,
    pub display_name_changed: bool,
    pub avatar_changed: bool,
    pub followers_delta: i64,
    pub following_delta: i64,
    pub posts_delta: i64,
    pub privacy_changed: bool,
    pub verified_changed: bool,
    pub summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountMonitorDto {
    pub id: String,
    pub investigation_id: String,
    pub account_id: String,
    pub platform: String,
    pub handle: String,
    pub interval_minutes: i64,
    pub enabled: bool,
    pub last_checked_at: Option<String>,
    pub last_status: String,
    pub last_diff: Option<MonitorDiffDto>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MonitorCheckResultDto {
    pub monitor: AccountMonitorDto,
    pub snapshot: Option<AccountProfileSnapshot>,
    pub diff: MonitorDiffDto,
    pub checked_at: String,
    pub status: String,
    pub message: String,
}

pub fn compute_snapshot_diff(
    prev: Option<&AccountProfileSnapshot>,
    curr: &AccountProfileSnapshot,
) -> MonitorDiffDto {
    let Some(prev_snap) = prev else {
        return MonitorDiffDto {
            has_changes: false,
            biography_changed: false,
            display_name_changed: false,
            avatar_changed: false,
            followers_delta: 0,
            following_delta: 0,
            posts_delta: 0,
            privacy_changed: false,
            verified_changed: false,
            summary: "baseline_recorded".to_string(),
        };
    };

    // A field one side does not have is unknown, not a change.
    fn changed<T: PartialEq>(a: &Option<T>, b: &Option<T>) -> bool {
        a.is_some() && b.is_some() && a != b
    }
    let delta = |a: Option<i64>, b: Option<i64>| a.zip(b).map_or(0, |(a, b)| b - a);

    let biography_changed = changed(&prev_snap.biography, &curr.biography);
    let display_name_changed = changed(&prev_snap.display_name, &curr.display_name);
    let avatar_changed = changed(&prev_snap.avatar_url, &curr.avatar_url);
    let followers_delta = delta(prev_snap.followers_count, curr.followers_count);
    let following_delta = delta(prev_snap.following_count, curr.following_count);
    let posts_delta = delta(prev_snap.media_count, curr.media_count);
    let privacy_changed = prev_snap.is_private != curr.is_private;
    let verified_changed = prev_snap.is_verified != curr.is_verified;

    let mut parts: Vec<String> = Vec::new();
    if biography_changed {
        parts.push("bio".to_string());
    }
    if display_name_changed {
        parts.push("name".to_string());
    }
    if avatar_changed {
        parts.push("avatar".to_string());
    }
    if followers_delta != 0 {
        parts.push(format!("followers:{followers_delta:+}"));
    }
    if following_delta != 0 {
        parts.push(format!("following:{following_delta:+}"));
    }
    if posts_delta != 0 {
        parts.push(format!("posts:{posts_delta:+}"));
    }
    if privacy_changed {
        parts.push("privacy".to_string());
    }
    if verified_changed {
        parts.push("verified".to_string());
    }

    let has_changes = !parts.is_empty();
    let summary = if has_changes {
        parts.join(", ")
    } else {
        "no_changes".to_string()
    };

    MonitorDiffDto {
        has_changes,
        biography_changed,
        display_name_changed,
        avatar_changed,
        followers_delta,
        following_delta,
        posts_delta,
        privacy_changed,
        verified_changed,
        summary,
    }
}

impl Database {
    pub fn list_account_monitors(
        &self,
        investigation_id: &str,
    ) -> Result<Vec<AccountMonitorDto>, DomainError> {
        let conn = self.lock_conn()?;
        let mut stmt = conn
            .prepare(
                "SELECT id, investigation_id, account_id, platform, handle, interval_minutes, enabled, last_checked_at, last_status, last_diff_json, created_at, updated_at
                 FROM account_monitors
                 WHERE investigation_id = ?1
                 ORDER BY updated_at DESC",
            )
            .map_err(|_| DomainError::StorageFailure)?;

        let rows = stmt
            .query_map(params![investigation_id], |row| {
                let diff_raw: Option<String> = row.get(9)?;
                let last_diff = diff_raw
                    .as_deref()
                    .and_then(|s| serde_json::from_str::<MonitorDiffDto>(s).ok());
                let enabled_int: i64 = row.get(6)?;
                Ok(AccountMonitorDto {
                    id: row.get(0)?,
                    investigation_id: row.get(1)?,
                    account_id: row.get(2)?,
                    platform: row.get(3)?,
                    handle: row.get(4)?,
                    interval_minutes: row.get(5)?,
                    enabled: enabled_int != 0,
                    last_checked_at: row.get(7)?,
                    last_status: row.get(8)?,
                    last_diff,
                    created_at: row.get(10)?,
                    updated_at: row.get(11)?,
                })
            })
            .map_err(|_| DomainError::StorageFailure)?;

        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|_| DomainError::StorageFailure)?);
        }
        Ok(out)
    }

    pub fn get_account_monitor_with_snapshot(
        &self,
        monitor_id: &str,
    ) -> Result<Option<(AccountMonitorDto, Option<AccountProfileSnapshot>)>, DomainError> {
        let conn = self.lock_conn()?;
        conn.query_row(
            "SELECT id, investigation_id, account_id, platform, handle, interval_minutes, enabled, last_checked_at, last_status, last_diff_json, last_snapshot_json, created_at, updated_at
             FROM account_monitors
             WHERE id = ?1",
            params![monitor_id],
            |row| {
                let diff_raw: Option<String> = row.get(9)?;
                let snap_raw: Option<String> = row.get(10)?;
                let last_diff = diff_raw
                    .as_deref()
                    .and_then(|s| serde_json::from_str::<MonitorDiffDto>(s).ok());
                let last_snap = snap_raw
                    .as_deref()
                    .and_then(|s| serde_json::from_str::<AccountProfileSnapshot>(s).ok());
                let enabled_int: i64 = row.get(6)?;
                Ok((
                    AccountMonitorDto {
                        id: row.get(0)?,
                        investigation_id: row.get(1)?,
                        account_id: row.get(2)?,
                        platform: row.get(3)?,
                        handle: row.get(4)?,
                        interval_minutes: row.get(5)?,
                        enabled: enabled_int != 0,
                        last_checked_at: row.get(7)?,
                        last_status: row.get(8)?,
                        last_diff,
                        created_at: row.get(11)?,
                        updated_at: row.get(12)?,
                    },
                    last_snap,
                ))
            },
        )
        .optional()
        .map_err(|_| DomainError::StorageFailure)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn upsert_account_monitor(
        &self,
        id: &str,
        investigation_id: &str,
        account_id: &str,
        platform: &str,
        handle: &str,
        interval_minutes: i64,
        enabled: bool,
        now: &str,
    ) -> Result<AccountMonitorDto, DomainError> {
        let conn = self.lock_conn()?;
        let clamped_interval = interval_minutes.clamp(5, 1440);
        let enabled_int: i64 = if enabled { 1 } else { 0 };
        conn.execute(
            "INSERT INTO account_monitors (id, investigation_id, account_id, platform, handle, interval_minutes, enabled, last_status, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'idle', ?8, ?8)
             ON CONFLICT(investigation_id, account_id) DO UPDATE SET
                platform = excluded.platform,
                handle = excluded.handle,
                interval_minutes = excluded.interval_minutes,
                enabled = excluded.enabled,
                updated_at = excluded.updated_at",
            params![
                id,
                investigation_id,
                account_id,
                platform,
                handle,
                clamped_interval,
                enabled_int,
                now
            ],
        )
        .map_err(|_| DomainError::StorageFailure)?;

        let row = conn
            .query_row(
                "SELECT id, investigation_id, account_id, platform, handle, interval_minutes, enabled, last_checked_at, last_status, last_diff_json, created_at, updated_at
                 FROM account_monitors
                 WHERE investigation_id = ?1 AND account_id = ?2",
                params![investigation_id, account_id],
                |row| {
                    let diff_raw: Option<String> = row.get(9)?;
                    let last_diff = diff_raw
                        .as_deref()
                        .and_then(|s| serde_json::from_str::<MonitorDiffDto>(s).ok());
                    let enabled_val: i64 = row.get(6)?;
                    Ok(AccountMonitorDto {
                        id: row.get(0)?,
                        investigation_id: row.get(1)?,
                        account_id: row.get(2)?,
                        platform: row.get(3)?,
                        handle: row.get(4)?,
                        interval_minutes: row.get(5)?,
                        enabled: enabled_val != 0,
                        last_checked_at: row.get(7)?,
                        last_status: row.get(8)?,
                        last_diff,
                        created_at: row.get(10)?,
                        updated_at: row.get(11)?,
                    })
                },
            )
            .map_err(|_| DomainError::StorageFailure)?;

        Ok(row)
    }

    pub fn record_monitor_check(
        &self,
        monitor_id: &str,
        history_id: &str,
        checked_at: &str,
        status: &str,
        diff: &MonitorDiffDto,
        snapshot: Option<&AccountProfileSnapshot>,
    ) -> Result<AccountMonitorDto, DomainError> {
        let diff_json = serde_json::to_string(diff).map_err(|_| DomainError::StorageFailure)?;
        let snap_json = snapshot
            .and_then(|s| serde_json::to_string(s).ok());

        let conn = self.lock_conn()?;
        if let Some(ref sjson) = snap_json {
            conn.execute(
                "UPDATE account_monitors
                 SET last_checked_at = ?2, last_status = ?3, last_diff_json = ?4, last_snapshot_json = ?5, updated_at = ?2
                 WHERE id = ?1",
                params![monitor_id, checked_at, status, diff_json, sjson],
            )
            .map_err(|_| DomainError::StorageFailure)?;
        } else {
            conn.execute(
                "UPDATE account_monitors
                 SET last_checked_at = ?2, last_status = ?3, last_diff_json = ?4, updated_at = ?2
                 WHERE id = ?1",
                params![monitor_id, checked_at, status, diff_json],
            )
            .map_err(|_| DomainError::StorageFailure)?;
        }

        conn.execute(
            "INSERT INTO monitor_check_history (id, monitor_id, checked_at, status, diff_json, snapshot_json)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![history_id, monitor_id, checked_at, status, diff_json, snap_json],
        )
        .map_err(|_| DomainError::StorageFailure)?;

        conn.query_row(
            "SELECT id, investigation_id, account_id, platform, handle, interval_minutes, enabled, last_checked_at, last_status, last_diff_json, created_at, updated_at
             FROM account_monitors WHERE id = ?1",
            params![monitor_id],
            |row| {
                let diff_raw: Option<String> = row.get(9)?;
                let last_diff = diff_raw
                    .as_deref()
                    .and_then(|s| serde_json::from_str::<MonitorDiffDto>(s).ok());
                let enabled_val: i64 = row.get(6)?;
                Ok(AccountMonitorDto {
                    id: row.get(0)?,
                    investigation_id: row.get(1)?,
                    account_id: row.get(2)?,
                    platform: row.get(3)?,
                    handle: row.get(4)?,
                    interval_minutes: row.get(5)?,
                    enabled: enabled_val != 0,
                    last_checked_at: row.get(7)?,
                    last_status: row.get(8)?,
                    last_diff,
                    created_at: row.get(10)?,
                    updated_at: row.get(11)?,
                })
            },
        )
        .map_err(|_| DomainError::StorageFailure)
    }

    pub fn delete_account_monitor(&self, monitor_id: &str) -> Result<(), DomainError> {
        let conn = self.lock_conn()?;
        conn.execute("DELETE FROM account_monitors WHERE id = ?1", params![monitor_id])
            .map_err(|_| DomainError::StorageFailure)?;
        Ok(())
    }
}
