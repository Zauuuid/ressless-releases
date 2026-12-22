use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::domain::entities::AuditEvent;
use crate::domain::error::DomainError;
use crate::domain::layers::{
    AccountSideState, ConnectionPath, ExpansionStatus, IndependentPathGroup,
    InvestigationIdentity, InvestigationSide, PathKind, PathVerificationStatus,
};
use crate::domain::new_id;
use crate::domain::repositories::{AuditRepository, InvestigationRepository};
use crate::infrastructure::database::Database;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ReportFormat {
    Json,
    Html,
    Pdf,
}

impl ReportFormat {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Json => "json",
            Self::Html => "html",
            Self::Pdf => "pdf",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "json" => Some(Self::Json),
            "html" => Some(Self::Html),
            "pdf" => Some(Self::Pdf),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CollectionLimitationEntry {
    pub account_id: String,
    pub side: InvestigationSide,
    pub status: ExpansionStatus,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LayersInvestigationReport {
    pub schema_version: String,
    pub investigation_id: String,
    pub investigation_title: String,
    pub generated_at: String,
    pub identities: Vec<InvestigationIdentity>,
    pub target_side_discoveries: Vec<AccountSideState>,
    pub investigator_side_discoveries: Vec<AccountSideState>,
    /// Strictly directed paths with verified current evidence.
    pub verified_observations: Vec<ConnectionPath>,
    /// Undirected proximity paths or paths relying on stale/partial evidence.
    pub analytical_hypotheses: Vec<ConnectionPath>,
    pub independent_path_groups: Vec<IndependentPathGroup>,
    pub collection_limitations: Vec<CollectionLimitationEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GeneratedReportArtifact {
    pub format: ReportFormat,
    pub file_name: String,
    pub path: String,
    pub size_bytes: usize,
    pub sha256: String,
    pub generated_at: String,
}

pub struct LayersReportService;

impl LayersReportService {
    pub fn build_report(
        db: &Database,
        investigation_id: &str,
        now_rfc3339: &str,
    ) -> Result<LayersInvestigationReport, DomainError> {
        let inv = db
            .get_investigation(investigation_id)?
            .ok_or(DomainError::NotFound)?;

        let identities = db.list_investigation_identities(investigation_id)?;
        let target_side_discoveries =
            db.list_account_side_states(investigation_id, Some(InvestigationSide::Target))?;
        let investigator_side_discoveries = db.list_account_side_states(
            investigation_id,
            Some(InvestigationSide::Investigator),
        )?;

        let all_paths = db.list_connection_paths(investigation_id, None)?;
        let mut verified_observations = Vec::new();
        let mut analytical_hypotheses = Vec::new();

        for path in all_paths {
            if path.path_kind == PathKind::Directed
                && path.verification_status == PathVerificationStatus::VerifiedCurrent
            {
                verified_observations.push(path);
            } else {
                analytical_hypotheses.push(path);
            }
        }

        let independent_path_groups = db.list_independent_path_groups(investigation_id, None)?;

        let collection_limitations = target_side_discoveries
            .iter()
            .chain(investigator_side_discoveries.iter())
            .filter(|s| {
                matches!(
                    s.expansion_status,
                    ExpansionStatus::Restricted
                        | ExpansionStatus::Failed
                        | ExpansionStatus::PartiallyExpanded
                )
            })
            .map(|s| CollectionLimitationEntry {
                account_id: s.account_id.clone(),
                side: s.side,
                status: s.expansion_status,
                reason: s.last_error_code.clone(),
            })
            .collect();

        Ok(LayersInvestigationReport {
            schema_version: "1.0.0".to_string(),
            investigation_id: investigation_id.to_string(),
            investigation_title: inv.title,
            generated_at: now_rfc3339.to_string(),
            identities,
            target_side_discoveries,
            investigator_side_discoveries,
            verified_observations,
            analytical_hypotheses,
            independent_path_groups,
            collection_limitations,
        })
    }

    pub fn generate_report(
        db: &Database,
        exports_dir: &Path,
        investigation_id: &str,
        format: ReportFormat,
        now_rfc3339: &str,
    ) -> Result<GeneratedReportArtifact, DomainError> {
        let report = Self::build_report(db, investigation_id, now_rfc3339)?;
        let bytes = match format {
            ReportFormat::Json => serde_json::to_vec_pretty(&report)
                .map_err(|_| DomainError::StorageFailure)?,
            ReportFormat::Html => render_html_report(&report).into_bytes(),
            ReportFormat::Pdf => render_pdf_report(&report),
        };

        fs::create_dir_all(exports_dir).map_err(|_| DomainError::StorageFailure)?;
        let safe_ts = now_rfc3339.replace(':', "-");
        let file_name = format!(
            "layers-report-{investigation_id}-{safe_ts}.{}",
            format.as_str()
        );
        let full_path = exports_dir.join(&file_name);
        fs::write(&full_path, &bytes).map_err(|_| DomainError::StorageFailure)?;

        let mut hasher = Sha256::new();
        hasher.update(&bytes);
        let sha256 = super::hex_digest(&hasher.finalize());

        db.record_audit_event(&AuditEvent {
            id: new_id(),
            actor: "local_user".to_string(),
            action: "export_layers_report".to_string(),
            target_type: "investigation".to_string(),
            target_id: investigation_id.to_string(),
            details_json: serde_json::json!({
                "format": format.as_str(),
                "fileName": file_name,
                "sha256": sha256,
                "verifiedCount": report.verified_observations.len(),
                "hypothesisCount": report.analytical_hypotheses.len(),
            })
            .to_string(),
            created_at: now_rfc3339.to_string(),
        })?;

        Ok(GeneratedReportArtifact {
            format,
            file_name,
            path: full_path.to_string_lossy().to_string(),
            size_bytes: bytes.len(),
            sha256,
            generated_at: now_rfc3339.to_string(),
        })
    }
}

fn html_escape(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn render_html_report(report: &LayersInvestigationReport) -> String {
    let mut out = String::new();
    out.push_str("<!DOCTYPE html><html lang=\"en\"><head><meta charset=\"utf-8\">");
    out.push_str("<title>Ressless LAYERS Report</title>");
    out.push_str("<style>body{font-family:system-ui,sans-serif;max-width:960px;margin:2rem auto;padding:0 1rem;color:#111;line-height:1.5}h1,h2{border-bottom:1px solid #ddd;padding-bottom:.3rem}.badge{display:inline-block;padding:.15rem .5rem;border-radius:4px;font-size:.8rem;font-weight:600}.verified{background:#dcfce7;color:#166534}.hypothesis{background:#fef9c3;color:#854d0e}.limit{background:#fee2e2;color:#991b1b}table{width:100%;border-collapse:collapse;margin:.75rem 0}th,td{border:1px solid #ddd;padding:.4rem;text-align:left;font-size:.9rem}</style>");
    out.push_str("</head><body>");
    out.push_str(&format!(
        "<h1>Ressless LAYERS Report: {}</h1>",
        html_escape(&report.investigation_title)
    ));
    out.push_str(&format!(
        "<p><strong>Investigation ID:</strong> {} | <strong>Generated:</strong> {}</p>",
        html_escape(&report.investigation_id),
        html_escape(&report.generated_at)
    ));

    out.push_str("<h2>Verified Observations <span class=\"badge verified\">Directed + Current</span></h2>");
    if report.verified_observations.is_empty() {
        out.push_str("<p>No verified current directed paths discovered within scope.</p>");
    } else {
        out.push_str("<ul>");
        for p in &report.verified_observations {
            out.push_str(&format!(
                "<li><code>{}</code> ({} hops)</li>",
                html_escape(&p.nodes.join(" -> ")),
                p.hop_count
            ));
        }
        out.push_str("</ul>");
    }

    out.push_str("<h2>Analytical Hypotheses <span class=\"badge hypothesis\">Proximity / Stale / Partial</span></h2>");
    if report.analytical_hypotheses.is_empty() {
        out.push_str("<p>No analytical hypothesis paths recorded.</p>");
    } else {
        out.push_str("<ul>");
        for p in &report.analytical_hypotheses {
            out.push_str(&format!(
                "<li><code>{}</code> ({:?} | {:?})</li>",
                html_escape(&p.nodes.join(" <-> ")),
                p.path_kind,
                p.verification_status
            ));
        }
        out.push_str("</ul>");
    }

    out.push_str("<h2>Collection Limitations <span class=\"badge limit\">Scope &amp; Restrictions</span></h2>");
    if report.collection_limitations.is_empty() {
        out.push_str("<p>No collection limitations recorded.</p>");
    } else {
        out.push_str("<table><thead><tr><th>Account</th><th>Side</th><th>Status</th><th>Reason</th></tr></thead><tbody>");
        for lim in &report.collection_limitations {
            out.push_str(&format!(
                "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                html_escape(&lim.account_id),
                lim.side.as_str(),
                lim.status.as_str(),
                html_escape(lim.reason.as_deref().unwrap_or("—"))
            ));
        }
        out.push_str("</tbody></table>");
    }

    out.push_str("</body></html>");
    out
}

fn pdf_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '(' => out.push_str("\\("),
            ')' => out.push_str("\\)"),
            c if c.is_ascii() && !c.is_control() => out.push(c),
            _ => out.push('?'),
        }
    }
    out
}

/// Minimal pure-Rust PDF 1.4 generator producing a valid multi-line Helvetica report.
fn render_pdf_report(report: &LayersInvestigationReport) -> Vec<u8> {
    let mut lines = vec![
        format!("Ressless LAYERS Report: {}", report.investigation_title),
        format!(
            "Investigation: {} | Generated: {}",
            report.investigation_id, report.generated_at
        ),
        format!(
            "Target discoveries: {} | Investigator discoveries: {}",
            report.target_side_discoveries.len(),
            report.investigator_side_discoveries.len()
        ),
        String::new(),
        "=== VERIFIED OBSERVATIONS (Directed + Current) ===".to_string(),
    ];
    if report.verified_observations.is_empty() {
        lines.push("  None".to_string());
    } else {
        for p in &report.verified_observations {
            lines.push(format!("  {} ({} hops)", p.nodes.join(" -> "), p.hop_count));
        }
    }

    lines.push(String::new());
    lines.push("=== ANALYTICAL HYPOTHESES (Proximity / Stale / Partial) ===".to_string());
    if report.analytical_hypotheses.is_empty() {
        lines.push("  None".to_string());
    } else {
        for p in &report.analytical_hypotheses {
            lines.push(format!(
                "  {} ({:?} / {:?})",
                p.nodes.join(" <-> "),
                p.path_kind,
                p.verification_status
            ));
        }
    }

    lines.push(String::new());
    lines.push("=== COLLECTION LIMITATIONS ===".to_string());
    if report.collection_limitations.is_empty() {
        lines.push("  None".to_string());
    } else {
        for l in &report.collection_limitations {
            lines.push(format!(
                "  {} [{}] {} ({})",
                l.account_id,
                l.side.as_str(),
                l.status.as_str(),
                l.reason.as_deref().unwrap_or("none")
            ));
        }
    }

    let mut content = String::from("BT\n/F1 10 Tf\n50 750 Td\n14 TL\n");
    for (idx, line) in lines.iter().take(48).enumerate() {
        if idx > 0 {
            content.push_str("T*\n");
        }
        content.push_str(&format!("({}) Tj\n", pdf_escape(line)));
    }
    content.push_str("ET\n");

    let mut pdf = Vec::new();
    pdf.extend_from_slice(b"%PDF-1.4\n");

    let mut offsets = vec![0usize];
    let objects = [
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n".to_string(),
        "2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n".to_string(),
        "3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >>\nendobj\n".to_string(),
        "4 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>\nendobj\n".to_string(),
        format!(
            "5 0 obj\n<< /Length {} >>\nstream\n{}endstream\nendobj\n",
            content.len(),
            content
        ),
    ];

    for obj in &objects {
        offsets.push(pdf.len());
        pdf.extend_from_slice(obj.as_bytes());
    }

    let xref_pos = pdf.len();
    pdf.extend_from_slice(format!("xref\n0 {}\n", offsets.len()).as_bytes());
    pdf.extend_from_slice(b"0000000000 65535 f \n");
    for off in offsets.iter().skip(1) {
        pdf.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes());
    }
    pdf.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref_pos}\n%%EOF\n",
            offsets.len()
        )
        .as_bytes(),
    );
    pdf
}
