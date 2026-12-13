//! PDF/A-2b of a sealed report, rendered by the engine from the same assembly as the DOCX
//! (ADR 0050).
//!
//! The DOCX stays the canonical artifact: the PDF is a second rendering of the sealed assembly,
//! stored as a blob and linked to the report by the DOCX hash. Producing one creates no assembly
//! version and touches neither the DOCX nor its seal. PDFs derived before ADR 0050 by Microsoft
//! Word or LibreOffice stay readable, labelled with the program that produced them.

mod service;

use crate::{Artifact, CoreError, Result};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub const PDF_EXTENSION: &str = "pdf";
pub const PDF_MEDIA_TYPE: &str = "application/pdf";

/// What produced a report PDF. New PDFs come from the engine; Word and LibreOffice only appear
/// on PDFs converted before ADR 0050, which stay readable and restorable.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub enum PdfRenderer {
    #[serde(rename = "aimob-engine")]
    AimobEngine,
    #[serde(rename = "word")]
    Word,
    #[serde(rename = "libreoffice")]
    LibreOffice,
}

impl PdfRenderer {
    /// Stable value recorded in the database.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::AimobEngine => "aimob-engine",
            Self::Word => "word",
            Self::LibreOffice => "libreoffice",
        }
    }

    pub fn parse(raw: &str) -> Result<Self> {
        match raw {
            "aimob-engine" => Ok(Self::AimobEngine),
            "word" => Ok(Self::Word),
            "libreoffice" => Ok(Self::LibreOffice),
            _ => Err(CoreError::integrity("Renderizador de PDF desconhecido no registro.")),
        }
    }
}

/// PDF of a report, linked to it by the hash of the DOCX rendered from the same assembly.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ReportPdf {
    pub id: Uuid,
    pub report_id: Uuid,
    /// SHA-256 of the sealed DOCX of the report.
    pub docx_sha256: String,
    pub artifact: Artifact,
    pub renderer: PdfRenderer,
    /// Layout version for the engine (`aimob_engine::PDF_LAYOUT_VERSION`), program version for
    /// the converters of older PDFs.
    pub renderer_version: String,
    pub created_at: String,
}

impl ReportPdf {
    /// Content-addressed descriptor of a stored PDF blob.
    pub fn pdf_artifact(sha256: String, size_bytes: usize) -> Artifact {
        Artifact {
            path: format!("sha256/{sha256}.{PDF_EXTENSION}"),
            sha256,
            media_type: PDF_MEDIA_TYPE.into(),
            size_bytes,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renderer_round_trips_its_stored_value() {
        for renderer in [PdfRenderer::AimobEngine, PdfRenderer::Word, PdfRenderer::LibreOffice] {
            assert_eq!(PdfRenderer::parse(renderer.as_str()).expect("known"), renderer);
            assert_eq!(serde_json::to_value(renderer).expect("json"), renderer.as_str());
        }
        assert!(PdfRenderer::parse("gotenberg").is_err());
    }
}
