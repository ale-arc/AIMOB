//! Canonical data structures and models for the Report bounded context.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReportKind {
    #[default]
    Full,
    Simplified,
    Projection,
}

impl std::fmt::Display for ReportKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Full => write!(f, "full"),
            Self::Simplified => write!(f, "simplified"),
            Self::Projection => write!(f, "projection"),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReportProjectionItem {
    pub designation: String,
    pub estimate: String,
    pub confidence_low: String,
    pub confidence_high: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReportAssembly {
    pub report_id: String,
    pub report_kind: ReportKind,
    pub title: String,
    pub requester: String,
    pub appraisal_code: String,
    pub revision: i32,
    pub prepared_at: String,
    pub purpose: String,
    pub objective: String,
    pub property_description: String,
    pub market_diagnosis: String,
    pub method: String,
    pub sample_count: usize,
    pub unit_value: String,
    pub total_value: String,
    pub currency: String,
    pub responsible_professional: String,
    pub professional_registration: String,
    pub base_date: String,
    pub statistics: BTreeMap<String, String>,
    pub projections: Vec<ReportProjectionItem>,
    pub raw_payload: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ReportRenderingProfile {
    pub profile_id: String,
    pub engine_version: String,
    pub renderer_build: String,
    pub locale: String,
    pub timezone: String,
    pub gotenberg_image: String,
    pub libreoffice_version: String,
    pub verapdf_version: String,
    pub verapdf_flavour: String,
    pub verapdf_ruleset: String,
    pub max_docx_size_bytes: usize,
    pub max_pdf_size_bytes: usize,
    pub timeout_seconds: u64,
}

impl Default for ReportRenderingProfile {
    fn default() -> Self {
        Self {
            profile_id: "aimob.rendering-profile.v1".to_string(),
            engine_version: "aimob-reports:1.0.0".to_string(),
            renderer_build: "aimob-worker-report:0.1.0".to_string(),
            locale: "pt-BR".to_string(),
            timezone: "America/Sao_Paulo".to_string(),
            gotenberg_image: "gotenberg/gotenberg:8.17.3".to_string(),
            libreoffice_version: "24.2.0".to_string(),
            verapdf_version: "1.28.2".to_string(),
            verapdf_flavour: "PDF/A-2b".to_string(),
            verapdf_ruleset: "default-2b".to_string(),
            max_docx_size_bytes: 50 * 1024 * 1024,
            max_pdf_size_bytes: 100 * 1024 * 1024,
            timeout_seconds: 120,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StoredArtifact {
    pub path: String,
    pub sha256: String,
    pub media_type: String,
    pub size_bytes: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PdfaArtifact {
    pub path: String,
    pub sha256: String,
    pub media_type: String,
    pub size_bytes: usize,
    pub profile: String,
    pub validation_status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ValidationReceipt {
    pub pdf_sha256: String,
    pub tool: String,
    pub version: String,
    pub flavour: String,
    pub ruleset: String,
    pub is_compliant: bool,
    pub job_count: usize,
    pub parsed_count: usize,
    pub encrypted_count: usize,
    pub memory_warning_count: usize,
    pub exception_count: usize,
    pub exit_code: i32,
    pub duration_ms: u64,
    pub raw_report_hash: String,
    pub validation_evidence_hash: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ReportProductionManifest {
    pub engine_version: String,
    pub report_kind: ReportKind,
    pub assembly_hash: String,
    pub rendering_profile_hash: String,
    pub docx: StoredArtifact,
    pub pdfa: PdfaArtifact,
    pub validation_receipt: ValidationReceipt,
    pub raw_report_hash: String,
    pub validation_evidence_hash: String,
    pub report_content_hash: String,
    pub hash_family: String,
    pub content_hash: String,
}
