use std::fs;
use std::path::PathBuf;

use desktop_lib::domain::discovery::{
    DiscoveredNeighbor, DiscoveryControl, DiscoverySource, FixedClock, NeighborPage,
    NeighborPageResult,
};
use desktop_lib::domain::entities::{
    Account, Investigation, InvestigationStatus, RelationshipDirection, ScanCompleteness,
};
use desktop_lib::domain::layers::{
    BidirectionalLayersEngine, InvestigationBudget, InvestigationMode, LayersInvestigationReport,
    LayersReportService, ReportFormat,
};
use desktop_lib::domain::repositories::{AccountRepository, InvestigationRepository};
use desktop_lib::domain::{canonical_account_key, new_id};
use desktop_lib::infrastructure::database::Database;

struct StaticSource {
    t_handle: String,
    i_handle: String,
}

impl DiscoverySource for StaticSource {
    fn source_id(&self) -> &str {
        "report_test_source"
    }

    fn fetch_neighbors(
        &self,
        account: &Account,
        _requested_fields: &[String],
        _cursor: Option<&str>,
    ) -> NeighborPageResult {
        let h = account.primary_handle.as_deref().unwrap_or("");
        if h == self.t_handle {
            return NeighborPageResult::Page(NeighborPage {
                neighbors: vec![DiscoveredNeighbor {
                    platform: "instagram".to_string(),
                    platform_account_id: None,
                    primary_handle: Some(self.i_handle.clone()),
                    display_name: Some(self.i_handle.clone()),
                    relationship_type: "follows".to_string(),
                    direction: RelationshipDirection::Directed,
                }],
                next_cursor: None,
                authorization_scope: "authorized".to_string(),
                completeness: ScanCompleteness::Complete,
            });
        }
        NeighborPageResult::NotAuthorized {
            authorization_scope: "restricted".to_string(),
            reason: "private_account",
        }
    }
}

#[test]
fn l6_generates_json_html_and_pdf_reports_with_verified_vs_hypothesis_separation() {
    let db = Database::open_in_memory().expect("open db");
    let now = "2026-12-20T12:00:00Z";
    db.create_investigation(&Investigation {
        id: "inv-l6".to_string(),
        title: "L6 Report <Security & Audit>".to_string(),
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
            platform_account_id: None,
            canonical_key: canonical_account_key("instagram", None, Some("t_l6")).unwrap(),
            primary_handle: Some("t_l6".to_string()),
            display_name: Some("Target L6".to_string()),
            created_at: now.to_string(),
            updated_at: now.to_string(),
        })
        .unwrap();
    let i = db
        .upsert_account(&Account {
            id: new_id(),
            platform: "instagram".to_string(),
            platform_account_id: None,
            canonical_key: canonical_account_key("instagram", None, Some("i_l6")).unwrap(),
            primary_handle: Some("i_l6".to_string()),
            display_name: Some("Investigator L6".to_string()),
            created_at: now.to_string(),
            updated_at: now.to_string(),
        })
        .unwrap();

    let clock = FixedClock::new(now);
    let engine = BidirectionalLayersEngine::new(&db, &clock, 30 * 24 * 3600);
    let budget = InvestigationBudget {
        investigation_id: "inv-l6".to_string(),
        max_target_depth: 2,
        max_investigator_depth: 2,
        max_accounts: 50,
        max_expansions: 10,
        max_requests: 50,
        desired_path_count: 2,
        stop_on_first_path: false,
        mode: InvestigationMode::Assisted,
        updated_at: now.to_string(),
    };
    engine
        .initialize_investigation("inv-l6", &t.id, &i.id, &budget)
        .unwrap();
    let source = StaticSource {
        t_handle: "t_l6".to_string(),
        i_handle: "i_l6".to_string(),
    };
    engine
        .run_assisted_session("inv-l6", &source, &DiscoveryControl::new())
        .unwrap();

    let temp = tempfile::tempdir().expect("tempdir");

    // 1. JSON
    let json_art =
        LayersReportService::generate_report(&db, temp.path(), "inv-l6", ReportFormat::Json, now)
            .unwrap();
    let json_bytes = fs::read(&json_art.path).unwrap();
    let parsed: LayersInvestigationReport = serde_json::from_slice(&json_bytes).unwrap();
    assert_eq!(parsed.verified_observations.len(), 1);
    assert_eq!(parsed.analytical_hypotheses.len(), 1);
    assert!(!parsed.collection_limitations.is_empty());

    // 2. HTML (with XSS escaping)
    let html_art =
        LayersReportService::generate_report(&db, temp.path(), "inv-l6", ReportFormat::Html, now)
            .unwrap();
    let html_str = fs::read_to_string(&html_art.path).unwrap();
    assert!(html_str.contains("L6 Report &lt;Security &amp; Audit&gt;"));
    assert!(html_str.contains("Verified Observations"));
    assert!(html_str.contains("Analytical Hypotheses"));
    assert!(html_str.contains("Collection Limitations"));

    // 3. PDF
    let pdf_art =
        LayersReportService::generate_report(&db, temp.path(), "inv-l6", ReportFormat::Pdf, now)
            .unwrap();
    let pdf_bytes = fs::read(&pdf_art.path).unwrap();
    assert!(pdf_bytes.starts_with(b"%PDF-1.4"));
    let pdf_text = String::from_utf8_lossy(&pdf_bytes);
    assert!(pdf_text.contains("%%EOF"));
    assert!(pdf_text.contains("VERIFIED OBSERVATIONS"));

    // Audit events recorded
    let audits = db.list_audit_events_for_investigation("inv-l6", 20).unwrap();
    let report_audits: Vec<_> = audits
        .iter()
        .filter(|a| a.action == "export_layers_report")
        .collect();
    assert_eq!(report_audits.len(), 3);
}

#[test]
fn l6_nsis_installer_hooks_require_explicit_user_confirmation() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let hook_path = manifest_dir.join("nsis").join("installer-hooks.nsh");
    let hook_src = fs::read_to_string(&hook_path).expect("read installer-hooks.nsh");
    assert!(hook_src.contains("NSIS_HOOK_POSTUNINSTALL"));
    assert!(hook_src.contains("MessageBox MB_YESNO"));
    assert!(hook_src.contains("IDYES"));
    assert!(hook_src.contains("RMDir /r \"$LOCALAPPDATA\\com.ressless.desktop\""));

    let tauri_conf =
        fs::read_to_string(manifest_dir.join("tauri.conf.json")).expect("read tauri.conf.json");
    assert!(tauri_conf.contains("./nsis/installer-hooks.nsh"));
}
