//! Keeps the free (no-key) lookup slow enough not to get the user's address blocked.

use crate::domain::entities::AppSetting;
use crate::domain::repositories::SettingsRepository;
use crate::infrastructure::database::Database;

const MIN_GAP_SECS: i64 = 20;
const BLOCK_SECS: i64 = 60 * 60;
const DAILY_LIMIT: u32 = 60;
/// One state per platform: a refusal from one must not pause the other.
fn key(platform: &str) -> String {
    format!("public_guest_guard_{platform}")
}

#[derive(Default, serde::Serialize, serde::Deserialize)]
struct State {
    day: String,
    used: u32,
    wait_until: String,
}

fn load(db: &Database, platform: &str) -> State {
    db.get_setting(&key(platform))
        .ok()
        .flatten()
        .and_then(|s| serde_json::from_str(&s.value_json).ok())
        .unwrap_or_default()
}

fn save(db: &Database, platform: &str, state: &State, now: &str) {
    if let Ok(value_json) = serde_json::to_string(state) {
        let _ = db.set_setting(&AppSetting {
            key: key(platform),
            value_json,
            updated_at: now.to_string(),
        });
    }
}

fn later(now: &str, seconds: i64) -> String {
    use time::{format_description::well_known::Rfc3339, Duration, OffsetDateTime};
    OffsetDateTime::parse(now, &Rfc3339)
        .ok()
        .and_then(|t| (t + Duration::seconds(seconds)).format(&Rfc3339).ok())
        .unwrap_or_else(|| now.to_string())
}

/// Reserves one free lookup, or says why it must wait.
pub fn acquire(db: &Database, platform: &str, now: &str) -> Result<(), &'static str> {
    let mut state = load(db, platform);
    let today = now.get(..10).unwrap_or(now);
    if state.day != today {
        state.day = today.to_string();
        state.used = 0;
    }
    if now < state.wait_until.as_str() {
        return Err("guest_wait");
    }
    if state.used >= DAILY_LIMIT {
        return Err("guest_daily_limit");
    }
    state.used += 1;
    state.wait_until = later(now, MIN_GAP_SECS);
    save(db, platform, &state, now);
    Ok(())
}

/// The platform refused us: stop asking for a while.
pub fn blocked(db: &Database, platform: &str, now: &str) {
    let mut state = load(db, platform);
    state.wait_until = later(now, BLOCK_SECS);
    save(db, platform, &state, now);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spaces_lookups_blocks_after_refusal_and_caps_the_day() {
        let db = Database::open_in_memory().unwrap();
        let t0 = "2026-01-01T10:00:00Z";
        assert_eq!(acquire(&db, "instagram", t0), Ok(()));
        assert_eq!(acquire(&db, "instagram", "2026-01-01T10:00:05Z"), Err("guest_wait"));
        assert_eq!(acquire(&db, "instagram", "2026-01-01T10:00:21Z"), Ok(()));
        blocked(&db, "instagram", "2026-01-01T10:00:22Z");
        assert_eq!(acquire(&db, "instagram", "2026-01-01T10:30:00Z"), Err("guest_wait"));
        assert_eq!(acquire(&db, "tiktok", "2026-01-01T10:30:00Z"), Ok(()));
        for i in 0..DAILY_LIMIT - 2 {
            assert_eq!(acquire(&db, "instagram", &later("2026-01-01T12:00:00Z", i64::from(i) * 30)), Ok(()));
        }
        assert_eq!(acquire(&db, "instagram", "2026-01-01T20:00:00Z"), Err("guest_daily_limit"));
        assert_eq!(acquire(&db, "instagram", "2026-01-02T00:00:30Z"), Ok(()));
    }
}
