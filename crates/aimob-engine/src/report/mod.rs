//! Pure report assembly and deterministic DOCX composition.
pub mod assembly;
pub mod chart;
pub mod cost_depreciation_document;
pub mod cost_evolutive_document;
pub mod docx;
pub mod factor_document;
mod framing;
pub mod income_scenarios_document;
pub mod models;
mod plain_docx;
pub mod sealed_analysis;
pub mod sections;
mod support;
pub use assembly::{is_safe_identifier, parse_report_assembly};
pub use docx::{create_deterministic_zip, render_docx, validate_docx_invariants};
pub use models::{ReportAssembly, ReportKind, ReportProjectionItem};
