//! PDF derived from a sealed report DOCX by a converter already installed on the machine (#746).
//!
//! The DOCX stays the canonical artifact: the PDF is a derived blob linked to it by hash, and
//! producing one creates no assembly version and touches neither the DOCX nor its seal. The
//! converters (LibreOffice, Microsoft Word) are adapters behind [`PdfConverter`]; nothing is
//! bundled or downloaded, and their absence only keeps the report in DOCX.
//!
//! "Gerar PDF/A" (#48) sits beside it: the same converters export PDF/A (LibreOffice 2b, Word
//! only 1b) and an installed veraPDF, when there is one, validates the result. The declared
//! part and level, the verdict and the veraPDF report are recorded with the PDF.

mod detect;
mod libreoffice;
mod pdfa;
pub mod process;
mod service;
mod verapdf;
mod word;

pub use detect::SystemConverters;
pub use libreoffice::LibreOffice;
pub use pdfa::{
    NO_PDFA_CONVERTER_REASON, NO_VALIDATOR_NOTICE, PDFA_REPORT_EXTENSION, PDFA_REPORT_MEDIA_TYPE,
    PdfaAvailability, PdfaEvidence, PdfaFlavour, PdfaResult, PdfaValidator, PdfaVerdict,
    VALIDATION_TIMEOUT, ValidatorInfo, ValidatorKind, WORD_ONLY_PDFA_NOTICE, choose_for_pdfa,
};
pub use verapdf::VeraPdf;
pub use word::Word;

use crate::{Artifact, CoreError, Result};
use serde::{Deserialize, Serialize};
use std::time::Duration;
use uuid::Uuid;

pub const PDF_EXTENSION: &str = "pdf";
pub const PDF_MEDIA_TYPE: &str = "application/pdf";

/// Longest a single conversion may run before the external process is ended.
pub const CONVERSION_TIMEOUT: Duration = Duration::from_secs(120);

/// Explanation shown when no converter is installed; the report remains available in DOCX.
pub const NO_CONVERTER_REASON: &str = "Nenhum conversor de PDF foi encontrado neste computador. \
     Instale o LibreOffice ou o Microsoft Word para gerar o PDF; o laudo continua disponível em DOCX.";

/// Installed program able to turn a DOCX into a PDF.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum ConverterKind {
    Word,
    #[serde(rename = "libreoffice")]
    LibreOffice,
}

impl ConverterKind {
    /// Stable value recorded in the database.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Word => "word",
            Self::LibreOffice => "libreoffice",
        }
    }

    pub fn parse(raw: &str) -> Result<Self> {
        match raw {
            "word" => Ok(Self::Word),
            "libreoffice" => Ok(Self::LibreOffice),
            _ => Err(CoreError::integrity("Conversor de PDF desconhecido no registro.")),
        }
    }

    /// Program name shown to the evaluator.
    pub fn label(self) -> &'static str {
        match self {
            Self::Word => "Microsoft Word",
            Self::LibreOffice => "LibreOffice",
        }
    }

    /// PDF/A this converter exports: Word's `UseISO19005_1` only reaches part 1.
    pub fn pdfa_flavour(self) -> PdfaFlavour {
        match self {
            Self::Word => PdfaFlavour::Pdfa1b,
            Self::LibreOffice => PdfaFlavour::Pdfa2b,
        }
    }
}

/// A converter found on this machine, with the version recorded on each PDF it produces.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ConverterInfo {
    pub kind: ConverterKind,
    pub label: String,
    pub version: String,
}

impl ConverterInfo {
    pub fn new(kind: ConverterKind, version: impl Into<String>) -> Self {
        Self { kind, label: kind.label().into(), version: version.into() }
    }
}

/// What the interface needs to offer, or explain the absence of, "Gerar PDF".
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ConverterAvailability {
    pub converters: Vec<ConverterInfo>,
    /// Present exactly when `converters` is empty.
    pub unavailable_reason: Option<String>,
    /// What "Gerar PDF/A" would produce, and whether it would be validated.
    pub pdfa: PdfaAvailability,
}

impl ConverterAvailability {
    pub fn new(
        converters: &[Box<dyn PdfConverter>],
        validator: Option<&dyn PdfaValidator>,
    ) -> Self {
        let pdfa = PdfaAvailability::new(converters, validator);
        let converters: Vec<ConverterInfo> = converters.iter().map(|c| c.info()).collect();
        let unavailable_reason = converters.is_empty().then(|| NO_CONVERTER_REASON.to_string());
        Self { converters, unavailable_reason, pdfa }
    }
}

/// Adapter of one installed converter. Both conversions run a blocking external process bounded
/// by [`CONVERSION_TIMEOUT`], inside a temporary directory removed when it returns.
pub trait PdfConverter: Send + Sync {
    fn info(&self) -> ConverterInfo;

    /// Converts DOCX bytes into PDF bytes.
    fn convert(&self, docx: &[u8]) -> Result<Vec<u8>>;

    /// Converts DOCX bytes into a PDF that declares the [`ConverterKind::pdfa_flavour`] of this
    /// converter. The declaration is the converter's; only a validator proves it.
    fn convert_pdfa(&self, docx: &[u8]) -> Result<Vec<u8>>;
}

/// Finds the converters installed on this machine, in order of preference, and the PDF/A
/// validator, when one is installed.
pub trait ConverterDetector: Send + Sync {
    fn detect(&self) -> Vec<Box<dyn PdfConverter>>;

    /// The installed PDF/A validator, with what it needs to run (veraPDF and Java).
    fn detect_validator(&self) -> Option<Box<dyn PdfaValidator>>;
}

/// Picks the requested converter, or the preferred one when none is named.
pub fn choose(
    converters: Vec<Box<dyn PdfConverter>>,
    requested: Option<ConverterKind>,
) -> Result<Box<dyn PdfConverter>> {
    if converters.is_empty() {
        return Err(CoreError::invalid(NO_CONVERTER_REASON));
    }
    let mut converters = converters.into_iter();
    match requested {
        None => Ok(converters.next().expect("non-empty")),
        Some(kind) => converters.find(|c| c.info().kind == kind).ok_or_else(|| {
            CoreError::invalid(format!(
                "O conversor {} não foi encontrado neste computador.",
                kind.label()
            ))
        }),
    }
}

/// PDF derived from a report DOCX, linked to it by the DOCX hash.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ReportPdf {
    pub id: Uuid,
    pub report_id: Uuid,
    /// SHA-256 of the sealed DOCX the PDF was converted from.
    pub docx_sha256: String,
    pub artifact: Artifact,
    pub converter: ConverterKind,
    pub converter_version: String,
    pub created_at: String,
    /// PDF/A declaration and validation evidence; `None` for the plain derived PDF and for every
    /// PDF recorded before #48, which is read as not PDF/A.
    #[serde(default)]
    pub pdfa: Option<PdfaEvidence>,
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

const SOURCE_FILENAME: &str = "laudo.docx";
const TARGET_FILENAME: &str = "laudo.pdf";
const MAX_REPORTED_ERROR_CHARS: usize = 400;

/// Paths of one conversion inside its own temporary directory.
pub(crate) struct Scratch<'a> {
    pub dir: &'a std::path::Path,
    pub source: &'a std::path::Path,
    pub target: &'a std::path::Path,
}

/// Writes the DOCX into a fresh temporary directory, lets `run` produce `laudo.pdf` there, and
/// returns the validated PDF bytes. The directory is removed on every path out.
pub(crate) fn convert_in_scratch(
    docx: &[u8],
    label: &str,
    run: impl FnOnce(&Scratch<'_>) -> Result<()>,
) -> Result<Vec<u8>> {
    let dir = tempfile::Builder::new().prefix("aimob-pdf-").tempdir()?;
    let source = dir.path().join(SOURCE_FILENAME);
    let target = dir.path().join(TARGET_FILENAME);
    std::fs::write(&source, docx)?;
    run(&Scratch { dir: dir.path(), source: &source, target: &target })?;
    let bytes = match std::fs::read(&target) {
        Ok(bytes) => bytes,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            return Err(CoreError::storage(format!("O {label} terminou sem gerar o PDF.")));
        }
        Err(err) => return Err(err.into()),
    };
    validate_pdf(&bytes)?;
    Ok(bytes)
}

/// Turns a process outcome into the conversion result, in the evaluator's words.
pub(crate) fn require_success(outcome: process::Outcome, label: &str) -> Result<()> {
    match outcome {
        process::Outcome::Exited { success: true, .. } => Ok(()),
        process::Outcome::Exited { success: false, stderr, stdout, .. } => {
            let detail = if stderr.trim().is_empty() { stdout } else { stderr };
            let detail: String = detail.trim().chars().take(MAX_REPORTED_ERROR_CHARS).collect();
            let suffix = if detail.is_empty() { String::new() } else { format!(": {detail}") };
            Err(CoreError::storage(format!("O {label} falhou ao converter o laudo{suffix}")))
        }
        process::Outcome::TimedOut => Err(CoreError::storage(format!(
            "O {label} não concluiu a conversão em {} s e foi encerrado.",
            CONVERSION_TIMEOUT.as_secs()
        ))),
    }
}

/// Refuses converter output that is not a PDF (empty, truncated or another format).
pub fn validate_pdf(bytes: &[u8]) -> Result<()> {
    let tail = &bytes[bytes.len().saturating_sub(1024)..];
    let has_eof = tail.windows(5).any(|window| window == b"%%EOF");
    if !bytes.starts_with(b"%PDF-") || !has_eof {
        return Err(CoreError::storage("O conversor não produziu um PDF válido."));
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Smallest DOCX Word and LibreOffice open, for the real-conversion tests.
    pub(crate) fn sample_docx() -> Vec<u8> {
        let content_types = br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#;
        let rels = br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#;
        let document = br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:r><w:t>Laudo de teste do AIMOB</w:t></w:r></w:p></w:body></w:document>"#;
        aimob_engine::report::create_deterministic_zip(&[
            ("[Content_Types].xml", content_types),
            ("_rels/.rels", rels),
            ("word/document.xml", document),
        ])
    }

    struct Fixed(ConverterKind);

    impl PdfConverter for Fixed {
        fn info(&self) -> ConverterInfo {
            ConverterInfo::new(self.0, "1")
        }
        fn convert(&self, _docx: &[u8]) -> Result<Vec<u8>> {
            Ok(Vec::new())
        }
        fn convert_pdfa(&self, _docx: &[u8]) -> Result<Vec<u8>> {
            Ok(Vec::new())
        }
    }

    pub(crate) fn fixed(kind: ConverterKind) -> Box<dyn PdfConverter> {
        Box::new(Fixed(kind))
    }

    fn both() -> Vec<Box<dyn PdfConverter>> {
        vec![fixed(ConverterKind::Word), fixed(ConverterKind::LibreOffice)]
    }

    #[test]
    fn availability_explains_the_absence_of_converters() {
        let none = ConverterAvailability::new(&[], None);
        assert!(none.converters.is_empty());
        assert_eq!(none.unavailable_reason.as_deref(), Some(NO_CONVERTER_REASON));

        let some = ConverterAvailability::new(&both(), None);
        assert_eq!(some.converters.len(), 2);
        assert_eq!(some.converters[1].label, "LibreOffice");
        assert!(some.unavailable_reason.is_none());
    }

    #[test]
    fn choose_takes_the_preferred_or_the_requested_converter() {
        assert_eq!(choose(both(), None).expect("first").info().kind, ConverterKind::Word);
        let picked = choose(both(), Some(ConverterKind::LibreOffice)).expect("requested");
        assert_eq!(picked.info().kind, ConverterKind::LibreOffice);

        let missing = choose(vec![fixed(ConverterKind::Word)], Some(ConverterKind::LibreOffice));
        assert!(
            matches!(missing.err(), Some(CoreError::Invalid(msg)) if msg.contains("LibreOffice"))
        );
        assert!(
            matches!(choose(Vec::new(), None).err(), Some(CoreError::Invalid(msg)) if msg == NO_CONVERTER_REASON)
        );
    }

    #[test]
    fn converter_kind_round_trips_its_stored_value() {
        for kind in [ConverterKind::Word, ConverterKind::LibreOffice] {
            assert_eq!(ConverterKind::parse(kind.as_str()).expect("known"), kind);
            assert_eq!(serde_json::to_value(kind).expect("json"), kind.as_str());
        }
        assert!(ConverterKind::parse("gotenberg").is_err());
    }

    #[test]
    fn validate_pdf_requires_header_and_trailer() {
        assert!(validate_pdf(b"%PDF-1.7\n1 0 obj\n%%EOF\n").is_ok());
        assert!(validate_pdf(b"").is_err());
        assert!(validate_pdf(b"PK\x03\x04 docx").is_err());
        assert!(validate_pdf(b"%PDF-1.7 truncado").is_err());
    }
}
