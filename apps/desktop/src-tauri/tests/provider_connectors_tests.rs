use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::Arc;
use std::thread;

use desktop_lib::domain::discovery::{DiscoveryControl, FixedClock};
use desktop_lib::domain::entities::{Account, Investigation, InvestigationStatus};
use desktop_lib::domain::layers::{
    BidirectionalLayersEngine, InvestigationBudget, InvestigationMode, PathKind,
};
use desktop_lib::domain::repositories::{AccountRepository, InvestigationRepository};
use desktop_lib::domain::{canonical_account_key, new_id};
use desktop_lib::infrastructure::connectors::{
    ApifyConnector, HikerApiConnector, LamaTokConnector, PublicGuestConnector,
    build_relationship_buckets, delete_provider_key, get_provider_key_status, set_provider_key,
};
use desktop_lib::infrastructure::database::{Database, ProviderRequestLogDto};
use desktop_lib::infrastructure::security::InMemorySecretStore;

type RouteHandler = Arc<dyn Fn(&str, &str) -> (u16, String) + Send + Sync>;

fn start_mock_server(handler: RouteHandler) -> (String, thread::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind mock server");
    let addr = listener.local_addr().unwrap();
    let base_url = format!("http://{addr}");

    let handle = thread::spawn(move || {
        // Serve up to 32 sequential HTTP requests in this test
        for stream in listener.incoming().take(32) {
            let Ok(mut stream) = stream else { break };
            let mut buf = [0u8; 4096];
            let n = stream.read(&mut buf).unwrap_or(0);
            if n == 0 {
                continue;
            }
            let req_text = String::from_utf8_lossy(&buf[..n]);
            let mut lines = req_text.lines();
            let request_line = lines.next().unwrap_or("");
            let path = request_line.split_whitespace().nth(1).unwrap_or("/");

            let mut access_key = String::new();
            for line in lines {
                if let Some((k, v)) = line.split_once(':')
                    && (k.trim().eq_ignore_ascii_case("x-access-key")
                        || k.trim().eq_ignore_ascii_case("authorization"))
                {
                    access_key = v.trim().to_string();
                }
            }

            let (status_code, body) = handler(path, &access_key);
            let status_text = match status_code {
                200 => "200 OK",
                401 => "401 Unauthorized",
                403 => "403 Forbidden",
                429 => "429 Too Many Requests",
                _ => "404 Not Found",
            };
            let resp = format!(
                "HTTP/1.1 {status_text}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            let _ = stream.write_all(resp.as_bytes());
            let _ = stream.flush();
        }
    });

    (base_url, handle)
}

#[test]
fn hikerapi_search_profile_stories_and_header_auth() {
    let handler: RouteHandler = Arc::new(|path, key| {
        if key != "secret-hiker-token" {
            return (401, r#"{"error":"unauthorized"}"#.to_string());
        }
        if path.starts_with("/v1/user/search") {
            return (
                200,
                r#"{"users":[{"pk":"101","username":"saad_ig","full_name":"Saad","profile_pic_url":"https://img/1.jpg","is_private":false,"is_verified":true,"follower_count":500,"following_count":120}]}"#.to_string(),
            );
        }
        if path.starts_with("/v2/user/by/username") {
            return (
                200,
                r#"{"user":{"pk":"101","username":"saad_ig","full_name":"Saad","biography":"OSINT researcher","profile_pic_url":"https://img/1.jpg","is_private":false,"is_verified":true,"follower_count":500,"following_count":120,"media_count":42}}"#.to_string(),
            );
        }
        if path.starts_with("/v2/user/stories") {
            return (
                200,
                r#"{"items":[{"pk":"st-1","media_type":1,"thumbnail_url":"https://img/st1.jpg","taken_at":"2026-12-20T10:00:00Z"}]}"#.to_string(),
            );
        }
        (404, "{}".to_string())
    });

    let (base_url, _srv) = start_mock_server(handler);
    let client = HikerApiConnector::with_base_url(&base_url, "secret-hiker-token").unwrap();

    let found = client.search_users("@saad").unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].username, "saad_ig");
    assert_eq!(found[0].platform_account_id.as_deref(), Some("101"));
    assert!(found[0].is_verified);

    let snap = client
        .fetch_profile_and_stories("saad_ig", "2026-12-21T01:00:00Z")
        .unwrap();
    assert_eq!(snap.biography.as_deref(), Some("OSINT researcher"));
    assert_eq!(snap.media_count, Some(42));
    assert!(snap.has_active_stories);
    assert_eq!(snap.stories.len(), 1);
}

#[test]
fn hikerapi_layers_live_expansion_and_following_followers_mutual_buckets() {
    let handler: RouteHandler = Arc::new(|path, key| {
        if key != "hiker-key" {
            return (401, "{}".to_string());
        }
        if path.contains("username=target_live") {
            return (200, r#"{"user":{"pk":"1","username":"target_live","is_private":false}}"#.to_string());
        }
        if path.contains("username=inv_live") {
            return (200, r#"{"user":{"pk":"2","username":"inv_live","is_private":false}}"#.to_string());
        }
        if path.contains("username=mutual_friend") {
            return (200, r#"{"user":{"pk":"3","username":"mutual_friend","is_private":false}}"#.to_string());
        }
        if path.starts_with("/g2/user/following?user_id=1") {
            // target_live follows mutual_friend and only_following
            return (
                200,
                r#"{"users":[{"pk":"3","username":"mutual_friend","full_name":"Mutual"},{"pk":"4","username":"only_following","full_name":"Following Only"}]}"#.to_string(),
            );
        }
        if path.starts_with("/g2/user/followers?user_id=1") {
            // mutual_friend and only_follower follow target_live
            return (
                200,
                r#"{"users":[{"pk":"3","username":"mutual_friend","full_name":"Mutual"},{"pk":"5","username":"only_follower","full_name":"Follower Only"}]}"#.to_string(),
            );
        }
        if path.starts_with("/g2/user/following?user_id=2") {
            return (200, r#"{"users":[]}"#.to_string());
        }
        if path.starts_with("/g2/user/followers?user_id=2") {
            // mutual_friend follows inv_live -> Directed path target_live -> mutual_friend -> inv_live!
            return (
                200,
                r#"{"users":[{"pk":"3","username":"mutual_friend","full_name":"Mutual"}]}"#.to_string(),
            );
        }
        (200, r#"{"users":[]}"#.to_string())
    });

    let (base_url, _srv) = start_mock_server(handler);
    let connector = HikerApiConnector::with_base_url(&base_url, "hiker-key").unwrap();

    let db = Database::open_in_memory().unwrap();
    let now = "2026-12-21T01:00:00Z";
    db.create_investigation(&Investigation {
        id: "inv-live".to_string(),
        title: "Live Test".to_string(),
        description: None,
        status: InvestigationStatus::Active,
        retention_days: None,
        created_at: now.to_string(),
        updated_at: now.to_string(),
    })
    .unwrap();

    let t = db
        .upsert_account(&Account {
            id: new_id(),
            platform: "instagram".to_string(),
            platform_account_id: Some("1".to_string()),
            canonical_key: canonical_account_key("instagram", Some("1"), Some("target_live")).unwrap(),
            primary_handle: Some("target_live".to_string()),
            display_name: Some("target_live".to_string()),
            created_at: now.to_string(),
            updated_at: now.to_string(),
        })
        .unwrap();
    let i = db
        .upsert_account(&Account {
            id: new_id(),
            platform: "instagram".to_string(),
            platform_account_id: Some("2".to_string()),
            canonical_key: canonical_account_key("instagram", Some("2"), Some("inv_live")).unwrap(),
            primary_handle: Some("inv_live".to_string()),
            display_name: Some("inv_live".to_string()),
            created_at: now.to_string(),
            updated_at: now.to_string(),
        })
        .unwrap();

    let clock = FixedClock::new(now);
    let engine = BidirectionalLayersEngine::new(&db, &clock, 30 * 24 * 3600);
    let budget = InvestigationBudget {
        investigation_id: "inv-live".to_string(),
        max_target_depth: 2,
        max_investigator_depth: 2,
        max_accounts: 100,
        max_expansions: 5,
        max_requests: 50,
        desired_path_count: 2,
        stop_on_first_path: true,
        mode: InvestigationMode::Assisted,
        updated_at: now.to_string(),
    };
    engine
        .initialize_investigation("inv-live", &t.id, &i.id, &budget)
        .unwrap();

    let out = engine
        .run_assisted_session("inv-live", &connector, &DiscoveryControl::new())
        .unwrap();
    assert_eq!(out.directed_paths_found, 1);

    let paths = db
        .list_connection_paths("inv-live", Some(PathKind::Directed))
        .unwrap();
    assert_eq!(paths[0].hop_count, 2);

    let buckets = build_relationship_buckets(&db, &t.id).unwrap();
    assert_eq!(buckets.following.len(), 2);
    assert_eq!(buckets.followers.len(), 2);
    assert_eq!(buckets.mutual.len(), 1);
    assert_eq!(buckets.mutual[0].handle, "mutual_friend");
}

#[test]
fn hikerapi_private_account_and_429_rate_limit_handled_safely() {
    let handler: RouteHandler = Arc::new(|path, _key| {
        if path.contains("username=priv_user") {
            return (200, r#"{"user":{"pk":"99","username":"priv_user","is_private":true}}"#.to_string());
        }
        if path.contains("username=rate_user") {
            return (429, r#"{"error":"rate limited"}"#.to_string());
        }
        (404, "{}".to_string())
    });
    let (base_url, _srv) = start_mock_server(handler);
    let connector = HikerApiConnector::with_base_url(&base_url, "k").unwrap();

    use desktop_lib::domain::discovery::{DiscoverySource, NeighborPageResult};
    let priv_acc = Account {
        id: "a1".to_string(),
        platform: "instagram".to_string(),
        platform_account_id: None,
        canonical_key: "instagram:handle:priv_user".to_string(),
        primary_handle: Some("priv_user".to_string()),
        display_name: None,
        created_at: "2026-12-21T01:00:00Z".to_string(),
        updated_at: "2026-12-21T01:00:00Z".to_string(),
    };
    let res1 = connector.fetch_neighbors(&priv_acc, &[], None);
    assert!(matches!(res1, NeighborPageResult::NotAuthorized { .. }));

    let rate_acc = Account {
        primary_handle: Some("rate_user".to_string()),
        ..priv_acc
    };
    let res2 = connector.fetch_neighbors(&rate_acc, &[], None);
    assert!(matches!(
        res2,
        NeighborPageResult::TransientFailure {
            error_code: "rate_limited"
        }
    ));
}

#[test]
fn lamatok_search_profile_and_layers_expansion() {
    let handler: RouteHandler = Arc::new(|path, key| {
        if key != "lama-secret" {
            return (401, "{}".to_string());
        }
        if path.starts_with("/v1/search/users") {
            return (
                200,
                r#"{"userList":[{"user":{"id":"tk1","uniqueId":"tk_saad","nickname":"Saad TK","verified":false,"privateAccount":false}}]}"#.to_string(),
            );
        }
        if path.starts_with("/v1/user/by/username") {
            return (
                200,
                r#"{"userInfo":{"user":{"id":"tk1","uniqueId":"tk_saad","nickname":"Saad TK","signature":"TikTok bio","privateAccount":false},"stats":{"followerCount":900,"followingCount":50,"videoCount":12}}}"#.to_string(),
            );
        }
        if path.starts_with("/v1/user/following/by/username") {
            return (
                200,
                r#"{"userList":[{"id":"tk2","uniqueId":"tk_friend","nickname":"Friend"}],"hasMore":false}"#.to_string(),
            );
        }
        if path.starts_with("/v1/user/followers/by/username") {
            return (200, r#"{"userList":[],"hasMore":false}"#.to_string());
        }
        (404, "{}".to_string())
    });

    let (base_url, _srv) = start_mock_server(handler);
    let client = LamaTokConnector::with_base_url(&base_url, "lama-secret").unwrap();

    let found = client.search_users("tk_saad").unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].username, "tk_saad");

    let snap = client
        .fetch_profile("tk_saad", "2026-12-21T01:00:00Z")
        .unwrap();
    assert_eq!(snap.biography.as_deref(), Some("TikTok bio"));
    assert_eq!(snap.followers_count, Some(900));
    assert_eq!(snap.media_count, Some(12));

    use desktop_lib::domain::discovery::NeighborPageResult;
    let acc = Account {
        id: "tk-acc".to_string(),
        platform: "tiktok".to_string(),
        platform_account_id: Some("tk1".to_string()),
        canonical_key: "tiktok:id:tk1".to_string(),
        primary_handle: Some("tk_saad".to_string()),
        display_name: None,
        created_at: "2026-12-21T01:00:00Z".to_string(),
        updated_at: "2026-12-21T01:00:00Z".to_string(),
    };
    let page = connector_fetch(&client, &acc);
    match page {
        NeighborPageResult::Page(p) => {
            assert_eq!(p.neighbors.len(), 1);
            assert_eq!(p.neighbors[0].primary_handle.as_deref(), Some("tk_friend"));
        }
        other => panic!("unexpected result: {other:?}"),
    }
}

fn connector_fetch(
    client: &LamaTokConnector,
    acc: &Account,
) -> desktop_lib::domain::discovery::NeighborPageResult {
    use desktop_lib::domain::discovery::DiscoverySource;
    client.fetch_neighbors(acc, &[], None)
}

#[test]
fn provider_secret_store_never_leaks_key_and_tracks_status() {
    let store = InMemorySecretStore::new();
    let initial = get_provider_key_status(&store).unwrap();
    assert!(!initial.hikerapi_configured);
    assert!(!initial.lamatok_configured);

    let after_set = set_provider_key(&store, "hikerapi", "hk_live_12345").unwrap();
    assert!(after_set.hikerapi_configured);
    assert!(!after_set.lamatok_configured);

    let after_both = set_provider_key(&store, "lamatok", "lt_live_67890").unwrap();
    assert!(after_both.hikerapi_configured);
    assert!(after_both.lamatok_configured);

    let after_del = delete_provider_key(&store, "hikerapi").unwrap();
    assert!(!after_del.hikerapi_configured);
    assert!(after_del.lamatok_configured);
}

#[test]
fn layers_target_only_expansion_without_investigator() {
    let handler: RouteHandler = Arc::new(|path, _| {
        if path.contains("username=target_only") {
            return (
                200,
                r#"{"user":{"pk":"77","username":"target_only","is_private":false}}"#.to_string(),
            );
        }
        if path.starts_with("/g2/user/following?user_id=77") {
            return (
                200,
                r#"{"users":[{"pk":"78","username":"friend_a","full_name":"Friend A"}]}"#.to_string(),
            );
        }
        if path.starts_with("/g2/user/followers?user_id=77") {
            return (
                200,
                r#"{"users":[{"pk":"78","username":"friend_a","full_name":"Friend A"}]}"#.to_string(),
            );
        }
        (200, r#"{"users":[]}"#.to_string())
    });

    let (base_url, _srv) = start_mock_server(handler);
    let connector = HikerApiConnector::with_base_url(&base_url, "k").unwrap();
    let db = Database::open_in_memory().unwrap();
    let now = "2026-12-21T01:00:00Z";
    db.create_investigation(&Investigation {
        id: "inv-target-only".to_string(),
        title: "Target Only".to_string(),
        description: None,
        status: InvestigationStatus::Active,
        retention_days: None,
        created_at: now.to_string(),
        updated_at: now.to_string(),
    })
    .unwrap();

    let t = db
        .upsert_account(&Account {
            id: new_id(),
            platform: "instagram".to_string(),
            platform_account_id: Some("77".to_string()),
            canonical_key: canonical_account_key("instagram", Some("77"), Some("target_only"))
                .unwrap(),
            primary_handle: Some("target_only".to_string()),
            display_name: Some("target_only".to_string()),
            created_at: now.to_string(),
            updated_at: now.to_string(),
        })
        .unwrap();

    let clock = FixedClock::new(now);
    let engine = BidirectionalLayersEngine::new(&db, &clock, 30 * 24 * 3600);
    let budget = InvestigationBudget {
        investigation_id: "inv-target-only".to_string(),
        max_target_depth: 1,
        max_investigator_depth: 1,
        max_accounts: 50,
        max_expansions: 5,
        max_requests: 20,
        desired_path_count: 3,
        stop_on_first_path: false,
        mode: InvestigationMode::Assisted,
        updated_at: now.to_string(),
    };
    engine
        .initialize_investigation_optional("inv-target-only", &t.id, None, &budget)
        .unwrap();

    let out = engine
        .run_assisted_session("inv-target-only", &connector, &DiscoveryControl::new())
        .unwrap();
    assert_eq!(out.directed_paths_found, 0);

    let buckets = build_relationship_buckets(&db, &t.id).unwrap();
    assert_eq!(buckets.following.len(), 1);
    assert_eq!(buckets.followers.len(), 1);
    assert_eq!(buckets.mutual.len(), 1);
    assert_eq!(buckets.mutual[0].handle, "friend_a");
}

#[test]
fn apify_connector_fetches_limits_profile_search_and_ig_tiktok_neighbors_against_mock_http() {
    let handler: RouteHandler = Arc::new(|path, auth| {
        if auth != "Bearer apify_mock_tok" {
            return (401, r#"{"error":"unauthorized"}"#.to_string());
        }
        if path == "/v2/users/me/limits" {
            return (
                200,
                r#"{"data":{"monthlyUsageCycle":{"startAt":"2026-12-01T00:00:00Z","endAt":"2026-12-29T00:00:00Z"},"limits":{"maxMonthlyUsageUsd":5.0,"maxMonthlyActorComputeUnits":20.0},"current":{"monthlyUsageUsd":0.75,"monthlyActorComputeUnits":1.25}}}"#.to_string(),
            );
        }
        if path.starts_with("/v2/acts/apify~instagram-profile-scraper/run-sync-get-dataset-items") {
            return (
                200,
                r#"[{"id":"901","username":"saad_ig","fullName":"Saad IG","biography":"Bio IG","profilePicUrlHD":"https://cdn/ig.jpg","private":false,"verified":true,"followersCount":450,"followsCount":120,"postsCount":18}]"#.to_string(),
            );
        }
        if path.starts_with("/v2/acts/clockworks~tiktok-profile-scraper/run-sync-get-dataset-items") {
            return (
                200,
                r#"[{"authorMeta":{"id":"801","name":"saad_tt","nickName":"Saad TT","signature":"Bio TT","avatar":"https://cdn/tt.jpg","privateAccount":false,"verified":false,"fans":900,"following":55,"video":12}}]"#.to_string(),
            );
        }
        if path.starts_with("/v2/acts/apify~instagram-followers-following-scraper/run-sync-get-dataset-items") {
            return (
                200,
                r#"[{"id":"501","username":"ally_ig","fullName":"Ally IG"}]"#.to_string(),
            );
        }
        if path.starts_with("/v2/acts/clockworks~tiktok-followers-scraper/run-sync-get-dataset-items") {
            return (
                200,
                r#"[{"connectionType":"following","authorMeta":{"id":"601","uniqueId":"ally_tt","nickname":"Ally TT"}}]"#.to_string(),
            );
        }
        (404, "{}".to_string())
    });

    let (base_url, _srv) = start_mock_server(handler);
    let ig_client = ApifyConnector::with_base_url(&base_url, "apify_mock_tok", "instagram").unwrap();
    let quota = ig_client.fetch_account_limits().unwrap();
    assert!((quota.monthly_usage_usd - 0.75).abs() < 1e-6);
    assert!((quota.max_monthly_usage_usd - 5.0).abs() < 1e-6);
    assert!((quota.remaining_usd - 4.25).abs() < 1e-6);

    let search_res = ig_client.search_users("@saad_ig").unwrap();
    assert_eq!(search_res.len(), 1);
    assert_eq!(search_res[0].username, "saad_ig");
    assert!(search_res[0].is_verified);

    let snap = ig_client
        .fetch_profile("saad_ig", "2026-12-21T03:00:00Z")
        .unwrap();
    assert_eq!(snap.biography.as_deref(), Some("Bio IG"));
    assert_eq!(snap.followers_count, Some(450));

    let tt_client = ApifyConnector::with_base_url(&base_url, "apify_mock_tok", "tiktok").unwrap();
    let tt_snap = tt_client
        .fetch_profile("saad_tt", "2026-12-21T03:00:00Z")
        .unwrap();
    assert_eq!(tt_snap.platform, "tiktok");
    assert_eq!(tt_snap.followers_count, Some(900));

    // Verify DiscoverySource neighbors on IG
    let db = Database::open_in_memory().unwrap();
    let now = "2026-12-21T03:00:00Z";
    db.create_investigation(&Investigation {
        id: "inv-apify-1".to_string(),
        title: "Apify IG".to_string(),
        description: None,
        status: InvestigationStatus::Active,
        retention_days: None,
        created_at: now.to_string(),
        updated_at: now.to_string(),
    })
    .unwrap();
    let acc = db
        .upsert_account(&Account {
            id: new_id(),
            platform: "instagram".to_string(),
            platform_account_id: Some("901".to_string()),
            canonical_key: canonical_account_key("instagram", Some("901"), Some("saad_ig"))
                .unwrap(),
            primary_handle: Some("saad_ig".to_string()),
            display_name: Some("Saad IG".to_string()),
            created_at: now.to_string(),
            updated_at: now.to_string(),
        })
        .unwrap();
    let clock = FixedClock::new(now);
    let engine = BidirectionalLayersEngine::new(&db, &clock, 30 * 24 * 3600);
    let budget = InvestigationBudget {
        investigation_id: "inv-apify-1".to_string(),
        max_target_depth: 1,
        max_investigator_depth: 1,
        max_accounts: 50,
        max_expansions: 3,
        max_requests: 10,
        desired_path_count: 3,
        stop_on_first_path: false,
        mode: InvestigationMode::Assisted,
        updated_at: now.to_string(),
    };
    engine
        .initialize_investigation_optional("inv-apify-1", &acc.id, None, &budget)
        .unwrap();
    engine
        .run_assisted_session("inv-apify-1", &ig_client, &DiscoveryControl::new())
        .unwrap();
    let buckets = build_relationship_buckets(&db, &acc.id).unwrap();
    assert_eq!(buckets.mutual.len(), 1);
    assert_eq!(buckets.mutual[0].handle, "ally_ig");
}

#[test]
fn provider_cache_and_usage_ledger_track_hits_misses_and_clear() {
    let db = Database::open_in_memory().unwrap();
    db.put_cached_provider_payload(
        "search:apify:instagram:saad",
        "apify",
        "instagram",
        "search",
        r#"[{"username":"saad"}]"#,
        "2026-12-21T03:00:00Z",
        "2026-12-22T03:00:00Z",
    )
    .unwrap();

    let hit = db
        .get_cached_provider_payload("search:apify:instagram:saad", "2026-12-21T04:00:00Z")
        .unwrap();
    assert!(hit.is_some());
    let expired = db
        .get_cached_provider_payload("search:apify:instagram:saad", "2026-12-23T00:00:00Z")
        .unwrap();
    assert!(expired.is_none());

    db.record_provider_request(&ProviderRequestLogDto {
        id: new_id(),
        provider: "apify".to_string(),
        platform: "instagram".to_string(),
        endpoint: "search".to_string(),
        target_handle: Some("saad".to_string()),
        cache_hit: false,
        http_status: Some(200),
        items_returned: 1,
        estimated_cost_usd: 0.01,
        created_at: "2026-12-21T03:00:00Z".to_string(),
    })
    .unwrap();
    db.record_provider_request(&ProviderRequestLogDto {
        id: new_id(),
        provider: "apify".to_string(),
        platform: "instagram".to_string(),
        endpoint: "search".to_string(),
        target_handle: Some("saad".to_string()),
        cache_hit: true,
        http_status: Some(200),
        items_returned: 1,
        estimated_cost_usd: 0.0,
        created_at: "2026-12-21T03:01:00Z".to_string(),
    })
    .unwrap();

    let summary = db.get_provider_usage_summary(10).unwrap();
    assert_eq!(summary.total_live_requests, 1);
    assert_eq!(summary.total_cache_hits, 1);
    assert_eq!(summary.requests_saved_by_cache, 1);
    assert_eq!(summary.cache_entries_count, 1);
    assert_eq!(summary.recent_logs.len(), 2);

    let cleared = db.clear_provider_cache().unwrap();
    assert_eq!(cleared, 3);
    assert_eq!(db.get_provider_usage_summary(10).unwrap().cache_entries_count, 0);
    assert_eq!(db.get_provider_usage_summary(10).unwrap().recent_logs.len(), 0);
}

#[test]
fn public_guest_connector_parses_public_profile_and_stops_cleanly_on_login_wall_or_429() {
    let handler: RouteHandler = Arc::new(|path, _auth| {
        if path == "/api/v1/users/web_profile_info/?username=public_saad" {
            return (
                200,
                r#"{"data":{"user":{"id":"301","username":"public_saad","full_name":"Public Saad","biography":"Free bio","profile_pic_url_hd":"https://cdn/guest.jpg","is_private":false,"is_verified":true,"edge_followed_by":{"count":2400},"edge_follow":{"count":180},"edge_owner_to_timeline_media":{"count":19}}}}"#.to_string(),
            );
        }
        if path == "/api/v1/users/web_profile_info/?username=walled_user" {
            return (429, r#"{"message":"Please wait a few minutes"}"#.to_string());
        }
        (404, "{}".to_string())
    });

    let (base_url, _srv) = start_mock_server(handler);
    let guest = PublicGuestConnector::with_base_url(&base_url, "instagram").unwrap();
    let snap = guest
        .fetch_profile("@public_saad", "2026-12-21T07:00:00Z")
        .unwrap();
    assert_eq!(snap.username, "public_saad");
    assert_eq!(snap.followers_count, Some(2400));
    assert_eq!(snap.avatar_url.as_deref(), Some("https://cdn/guest.jpg"));

    let wall_err = guest.fetch_profile("walled_user", "2026-12-21T07:00:00Z");
    assert!(wall_err.is_err());
}

#[test]
fn public_guest_opengraph_fallback_parses_ig_and_tiktok_at_zero_cost() {
    let handler: RouteHandler = Arc::new(|path, _auth| {
        if path == "/api/v1/users/web_profile_info/?username=og_saad" {
            return (403, "{}".to_string());
        }
        if path == "/og_saad/" {
            return (
                200,
                r#"<html><head>
                    <meta property="og:title" content="Saad OG (@og_saad) • Instagram photos and videos" />
                    <meta property="og:image" content="https://cdn.example/og_saad.jpg" />
                    <meta name="description" content="12.5K Followers, 410 Following, 89 Posts - Public bio here" />
                </head></html>"#
                    .to_string(),
            );
        }
        if path == "/@tk_og" {
            return (
                200,
                r#"<html><head>
                    <meta property="og:title" content="Tariq TK (@tk_og) | TikTok" />
                    <meta property="og:image" content="https://cdn.example/tk_og.jpg" />
                    <meta property="og:description" content="TikTok public bio" />
                </head></html>"#
                    .to_string(),
            );
        }
        (404, "{}".to_string())
    });

    let (base_url, _srv) = start_mock_server(handler);
    let ig_guest = PublicGuestConnector::with_base_url(&base_url, "instagram").unwrap();
    let ig_snap = ig_guest
        .fetch_profile("og_saad", "2026-12-21T09:00:00Z")
        .unwrap();
    assert_eq!(ig_snap.display_name.as_deref(), Some("Saad OG"));
    assert_eq!(
        ig_snap.avatar_url.as_deref(),
        Some("https://cdn.example/og_saad.jpg")
    );
    assert_eq!(ig_snap.followers_count, Some(12500));
    assert_eq!(ig_snap.following_count, Some(410));
    assert_eq!(ig_snap.media_count, Some(89));

    let tk_guest = PublicGuestConnector::with_base_url(&base_url, "tiktok").unwrap();
    let tk_snap = tk_guest
        .fetch_profile("tk_og", "2026-12-21T09:00:00Z")
        .unwrap();
    assert_eq!(tk_snap.display_name.as_deref(), Some("Tariq TK"));
    assert_eq!(
        tk_snap.avatar_url.as_deref(),
        Some("https://cdn.example/tk_og.jpg")
    );
    assert_eq!(tk_snap.biography.as_deref(), Some("TikTok public bio"));
}

#[test]
fn public_guest_tiktok_oembed_fallback_parses_official_profile_at_zero_cost() {
    let handler: RouteHandler = Arc::new(|path, _auth| {
        if path == "/@tk_embed" {
            return (200, "<html><body><script>/* interstitial */</script></body></html>".to_string());
        }
        if path == "/oembed?url=https://www.tiktok.com/@tk_embed" {
            return (
                200,
                r#"{"version":"1.0","type":"rich","title":"Official Creator Bio","author_name":"Tariq Official","embed_product_id":"tk_embed"}"#
                    .to_string(),
            );
        }
        (404, "{}".to_string())
    });

    let (base_url, _srv) = start_mock_server(handler);
    let tk_guest = PublicGuestConnector::with_base_url(&base_url, "tiktok").unwrap();
    let snap = tk_guest
        .fetch_profile("tk_embed", "2026-12-21T18:00:00Z")
        .unwrap();
    assert_eq!(snap.username, "tk_embed");
    assert_eq!(snap.display_name.as_deref(), Some("Tariq Official"));
    assert_eq!(snap.biography.as_deref(), Some("Official Creator Bio"));
}

#[test]
fn validate_platform_handle_blocks_arabic_spaces_and_urls() {
    use desktop_lib::infrastructure::connectors::validate_platform_handle;

    assert!(validate_platform_handle("instagram", "سعد").is_err());
    assert!(validate_platform_handle("instagram", "bad handle").is_err());
    assert!(validate_platform_handle("instagram", "https://instagram.com/saad").is_err());
    assert!(validate_platform_handle("instagram", ".bad.").is_err());
    assert!(validate_platform_handle("tiktok", "a").is_err());

    assert_eq!(
        validate_platform_handle("instagram", "@Saad_99").unwrap(),
        "saad_99"
    );
    assert_eq!(
        validate_platform_handle("tiktok", "@tk.user_1").unwrap(),
        "tk.user_1"
    );
}

#[test]
fn github_releases_client_parses_versions_and_exe_assets_offline() {
    use desktop_lib::infrastructure::connectors::GithubReleasesClient;

    let handler: RouteHandler = Arc::new(|path, _auth| {
        if path.starts_with("/repos/saad/ressless/releases") {
            return (
                200,
                r#"[
                  {
                    "tag_name": "v0.3.0",
                    "name": "Ressless v0.3.0",
                    "body": "- Added new features",
                    "published_at": "2026-12-25T10:00:00Z",
                    "prerelease": false,
                    "draft": false,
                    "assets": [
                      {"name": "Ressless_0.3.0_x64-setup.exe", "browser_download_url": "https://example.com/Ressless_0.3.0_x64-setup.exe", "size": 20480000}
                    ]
                  },
                  {
                    "tag_name": "v0.2.0",
                    "name": "Ressless v0.2.0",
                    "body": "Current release",
                    "published_at": "2026-12-21T08:00:00Z",
                    "prerelease": false,
                    "draft": false,
                    "assets": []
                  }
                ]"#
                .to_string(),
            );
        }
        (404, "{}".to_string())
    });

    let (base_url, _srv) = start_mock_server(handler);
    let client = GithubReleasesClient::with_base_url(&base_url).unwrap();
    let releases = client
        .list_releases("saad/ressless", None, "0.2.0")
        .unwrap();
    assert_eq!(releases.len(), 2);
    assert!(releases[0].is_newer);
    assert!(!releases[0].is_current);
    assert_eq!(
        releases[0].installer_name.as_deref(),
        Some("Ressless_0.3.0_x64-setup.exe")
    );
    assert!(!releases[1].is_newer);
    assert!(releases[1].is_current);
}

#[test]
fn account_monitor_crud_and_diff_engine_work_offline() {
    use desktop_lib::infrastructure::connectors::AccountProfileSnapshot;
    use desktop_lib::infrastructure::database::compute_snapshot_diff;

    let db = Database::open_in_memory().unwrap();
    let created = db
        .upsert_account_monitor(
            "mon-1",
            "inv-1",
            "acc-1",
            "instagram",
            "saad_99",
            15,
            true,
            "2026-12-21T08:00:00Z",
        )
        .unwrap();
    assert_eq!(created.interval_minutes, 15);
    assert!(created.enabled);

    let snap1 = AccountProfileSnapshot {
        platform: "instagram".to_string(),
        platform_account_id: Some("1".to_string()),
        username: "saad_99".to_string(),
        display_name: Some("Saad".to_string()),
        biography: Some("Old bio".to_string()),
        avatar_url: Some("https://cdn/old.jpg".to_string()),
        is_private: false,
        is_verified: false,
        followers_count: Some(100),
        following_count: Some(50),
        media_count: Some(10),
        likes_count: None,
        reposts_count: None,
        data_source: Some("public_guest".to_string()),
        is_partial: false,
        has_active_stories: false,
        stories: Vec::new(),
        observed_at: "2026-12-21T08:00:00Z".to_string(),
    };
    let snap2 = AccountProfileSnapshot {
        biography: Some("New bio".to_string()),
        followers_count: Some(112),
        ..snap1.clone()
    };

    let diff = compute_snapshot_diff(Some(&snap1), &snap2);
    assert!(diff.has_changes);
    assert!(diff.biography_changed);
    assert_eq!(diff.followers_delta, 12);

    // A source that returns less must not look like a change.
    let poorer = AccountProfileSnapshot {
        biography: None,
        followers_count: None,
        ..snap1.clone()
    };
    assert!(!compute_snapshot_diff(Some(&snap1), &poorer).has_changes);

    let updated = db
        .record_monitor_check(
            "mon-1",
            "hist-1",
            "2026-12-21T08:15:00Z",
            "changed",
            &diff,
            Some(&snap2),
        )
        .unwrap();
    assert_eq!(updated.last_status, "changed");
    assert_eq!(db.list_account_monitors("inv-1").unwrap().len(), 1);
    db.delete_account_monitor("mon-1").unwrap();
    assert!(db.list_account_monitors("inv-1").unwrap().is_empty());
}

#[test]
fn apify_tiktok_parses_nested_author_meta_and_videos_flexibly() {
    use desktop_lib::infrastructure::connectors::ApifyConnector;

    let handler: RouteHandler = Arc::new(|path, _key| {
        if path.contains("clockworks~tiktok-profile-scraper") {
            return (
                200,
                r#"[
                    {
                        "id": "741001",
                        "webVideoUrl": "https://www.tiktok.com/@tiktok/video/741001",
                        "createTimeISO": "2026-12-20T12:00:00Z",
                        "isRepost": false,
                        "videoMeta": { "coverUrl": "https://cdn.example/v1.jpg" },
                        "authorMeta": {
                            "id": "107955",
                            "name": "tiktok",
                            "nickName": "TikTok",
                            "signature": "Official TikTok Bio",
                            "avatar": "https://cdn.example/tt_avatar.jpg",
                            "verified": true,
                            "privateAccount": false,
                            "fans": 84500000,
                            "following": 12,
                            "video": 1150,
                            "heart": 340000000
                        }
                    },
                    {
                        "id": "741002",
                        "webVideoUrl": "https://www.tiktok.com/@tiktok/video/741002",
                        "createTimeISO": "2026-12-19T10:00:00Z",
                        "isRepost": true,
                        "videoMeta": { "coverUrl": "https://cdn.example/v2.jpg" },
                        "authorMeta": { "id": "107955", "name": "tiktok" }
                    }
                ]"#
                .to_string(),
            );
        }
        (404, "{}".to_string())
    });

    let (base_url, _srv) = start_mock_server(handler);
    let connector = ApifyConnector::with_base_url(&base_url, "apify-test-key", "tiktok").unwrap();
    let snap = connector
        .fetch_profile("tiktok", "2026-12-21T10:00:00Z")
        .unwrap();

    assert_eq!(snap.platform, "tiktok");
    assert_eq!(snap.username, "tiktok");
    assert_eq!(snap.display_name.as_deref(), Some("TikTok"));
    assert_eq!(snap.biography.as_deref(), Some("Official TikTok Bio"));
    assert_eq!(snap.avatar_url.as_deref(), Some("https://cdn.example/tt_avatar.jpg"));
    assert_eq!(snap.followers_count, Some(84_500_000));
    assert_eq!(snap.following_count, Some(12));
    assert_eq!(snap.media_count, Some(1150));
    assert_eq!(snap.likes_count, Some(340_000_000));
    assert_eq!(snap.reposts_count, Some(1));
    assert_eq!(snap.data_source.as_deref(), Some("apify"));
    assert!(!snap.is_partial);
    assert_eq!(snap.stories.len(), 2);
    assert_eq!(snap.stories[1].media_type, "repost");
}

#[test]
fn apify_instagram_extracts_latest_posts_thumbnails() {
    use desktop_lib::infrastructure::connectors::ApifyConnector;

    let handler: RouteHandler = Arc::new(|path, _key| {
        if path.contains("apify~instagram-profile-scraper") {
            return (
                200,
                r#"[{
                    "id": "ig-1",
                    "username": "nasa",
                    "fullName": "NASA",
                    "biography": "Space agency",
                    "profilePicUrlHD": "https://cdn.example/nasa.jpg",
                    "followersCount": 97000000,
                    "followsCount": 75,
                    "postsCount": 4200,
                    "latestPosts": [
                        { "id": "p1", "type": "Image", "displayUrl": "https://cdn.example/p1.jpg", "url": "https://instagram.com/p/1", "timestamp": "2026-12-20T00:00:00Z" },
                        { "id": "p2", "type": "Video", "displayUrl": "https://cdn.example/p2.jpg", "url": "https://instagram.com/p/2", "timestamp": "2026-12-19T00:00:00Z" }
                    ]
                }]"#
                .to_string(),
            );
        }
        (404, "{}".to_string())
    });

    let (base_url, _srv) = start_mock_server(handler);
    let connector = ApifyConnector::with_base_url(&base_url, "apify-test-key", "instagram").unwrap();
    let snap = connector
        .fetch_profile("nasa", "2026-12-21T10:00:00Z")
        .unwrap();

    assert_eq!(snap.stories.len(), 2);
    assert_eq!(snap.stories[0].media_type, "post_photo");
    assert_eq!(snap.stories[1].media_type, "post_video");
    assert!(!snap.is_partial);
}

#[test]
fn public_guest_tiktok_oembed_marks_snapshot_partial() {
    use desktop_lib::infrastructure::connectors::PublicGuestConnector;

    let handler: RouteHandler = Arc::new(|path, _key| {
        if path.starts_with("/oembed") {
            return (
                200,
                r#"{"author_name":"Demo Creator","embed_product_id":"demo_tt","title":"Creator"}"#.to_string(),
            );
        }
        (200, "<html><body>JS challenge</body></html>".to_string())
    });

    let (base_url, _srv) = start_mock_server(handler);
    let guest = PublicGuestConnector::with_base_url(&base_url, "tiktok").unwrap();
    let snap = guest
        .fetch_profile("demo_tt", "2026-12-21T10:00:00Z")
        .unwrap();
    assert!(snap.is_partial);
    assert_eq!(snap.data_source.as_deref(), Some("tiktok_oembed_partial"));
}

#[test]
fn github_updater_extracts_sha256_tracks_progress_and_rejects_mismatch() {
    use desktop_lib::infrastructure::connectors::github_releases::{
        GithubReleasesClient, extract_sha256_from_body,
    };
    use sha2::{Digest, Sha256};

    let sample_body = "## Integrity\n- **SHA-256:** `0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef`";
    assert_eq!(
        extract_sha256_from_body(sample_body).as_deref(),
        Some("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef")
    );

    let fake_pe = b"MZ_FAKE_NSIS_INSTALLER_PAYLOAD_FOR_TEST".to_vec();
    let expected_hex: String = Sha256::digest(&fake_pe)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();

    let handler: RouteHandler = Arc::new(move |path, _auth| {
        if path == "/RessLess_0.2.2_x64-setup.exe" {
            return (
                200,
                String::from_utf8(fake_pe.clone()).unwrap(),
            );
        }
        (404, "not found".to_string())
    });
    let (base_url, _srv) = start_mock_server(handler);
    let client = GithubReleasesClient::with_base_url(&base_url).unwrap();
    let tmp = tempfile::tempdir().unwrap();

    let mut progress_calls = 0usize;
    let ok_path = client
        .download_installer_with_progress(
            &format!("{base_url}/RessLess_0.2.2_x64-setup.exe"),
            "RessLess_0.2.2_x64-setup.exe",
            tmp.path(),
            None,
            Some(&expected_hex),
            |downloaded, _total| {
                if downloaded > 0 {
                    progress_calls += 1;
                }
            },
        )
        .unwrap();
    assert!(ok_path.exists());
    assert!(progress_calls >= 1);

    let bad_res = client.download_installer_with_progress(
        &format!("{base_url}/RessLess_0.2.2_x64-setup.exe"),
        "RessLess_0.2.2_x64-setup.exe",
        tmp.path(),
        None,
        Some("ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff"),
        |_, _| {},
    );
    assert!(bad_res.is_err());
}
