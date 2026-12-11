//! PDF/A of the report (#48): the part and level a converter declares, the validator that may
//! prove it, and the evidence recorded with the PDF.

use super::{ConverterKind, PdfConverter};
use crate::{Artifact, CoreError, Result};
use serde::{Deserialize, Serialize};
use std::time::Duration;

pub const PDFA_REPORT_EXTENSION: &str = "json";
pub const PDFA_REPORT_MEDIA_TYPE: &str = "application/json";

/// Longest a single validation may run before the external process tree is ended.
pub const VALIDATION_TIMEOUT: Duration = Duration::from_secs(120);

/// Explanation shown when no installed converter exports PDF/A.
pub const NO_PDFA_CONVERTER_REASON: &str = "Nenhum conversor capaz de gerar PDF/A foi encontrado \
     neste computador. Instale o LibreOffice para gerar o laudo em PDF/A-2b.";

/// Shown when only Word is installed: its PDF/A is part 1, not the 2b the report calls for.
pub const WORD_ONLY_PDFA_NOTICE: &str = "Só o Microsoft Word foi encontrado: o PDF/A sai como \
     PDF/A-1b, formato de arquivamento que não é o PDF/A-2b. Instale o LibreOffice para gerar o \
     PDF/A-2b.";

/// Shown when veraPDF, or the Java it runs on, is missing.
pub const NO_VALIDATOR_NOTICE: &str = "O veraPDF (com Java) não foi encontrado neste \
     computador: o PDF/A sai declarado pelo conversor, não validado.";

/// PDF/A part and conformance level (ISO 19005) a converter declares.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum PdfaFlavour {
    #[serde(rename = "1b")]
    Pdfa1b,
    #[serde(rename = "2b")]
    Pdfa2b,
}

impl PdfaFlavour {
    /// ISO 19005 part.
    pub fn part(self) -> i64 {
        match self {
            Self::Pdfa1b => 1,
            Self::Pdfa2b => 2,
        }
    }

    /// Conformance level.
    pub fn level(self) -> &'static str {
        "b"
    }

    /// veraPDF `--flavour` value.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pdfa1b => "1b",
            Self::Pdfa2b => "2b",
        }
    }

    pub fn from_parts(part: i64, level: &str) -> Result<Self> {
        match (part, level) {
            (1, "b") => Ok(Self::Pdfa1b),
            (2, "b") => Ok(Self::Pdfa2b),
            _ => Err(CoreError::integrity("Parte ou nível PDF/A desconhecido no registro.")),
        }
    }
}

/// Outcome of the PDF/A validation recorded with the PDF.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PdfaResult {
    /// The validator found the PDF conforming to the declared flavour.
    Conforme,
    /// The validator rejected it: the PDF is kept but never presented as PDF/A.
    Reprovado,
    /// No validator was installed: PDF/A declared by the converter only.
    NaoValidado,
}

impl PdfaResult {
    /// Stable value recorded in the database.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Conforme => "conforme",
            Self::Reprovado => "reprovado",
            Self::NaoValidado => "nao_validado",
        }
    }

    pub fn parse(raw: &str) -> Result<Self> {
        match raw {
            "conforme" => Ok(Self::Conforme),
            "reprovado" => Ok(Self::Reprovado),
            "nao_validado" => Ok(Self::NaoValidado),
            _ => {
                Err(CoreError::integrity("Resultado de validação PDF/A desconhecido no registro."))
            }
        }
    }
}

/// Installed program able to validate a PDF/A.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ValidatorKind {
    #[serde(rename = "verapdf")]
    VeraPdf,
}

impl ValidatorKind {
    /// Stable value recorded in the database.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::VeraPdf => "verapdf",
        }
    }

    pub fn parse(raw: &str) -> Result<Self> {
        match raw {
            "verapdf" => Ok(Self::VeraPdf),
            _ => Err(CoreError::integrity("Validador PDF/A desconhecido no registro.")),
        }
    }

    /// Program name shown to the evaluator.
    pub fn label(self) -> &'static str {
        match self {
            Self::VeraPdf => "veraPDF",
        }
    }
}

/// A validator found on this machine, with the version recorded on each verdict.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ValidatorInfo {
    pub kind: ValidatorKind,
    pub label: String,
    pub version: String,
}

impl ValidatorInfo {
    pub fn new(kind: ValidatorKind, version: impl Into<String>) -> Self {
        Self { kind, label: kind.label().into(), version: version.into() }
    }
}

/// What the validator concluded, with its machine-readable report.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PdfaVerdict {
    pub compliant: bool,
    /// The validator's JSON report, kept as evidence.
    pub report: Vec<u8>,
}

/// Adapter of one installed validator. `validate` runs a blocking external process bounded by
/// [`VALIDATION_TIMEOUT`], inside a temporary directory removed when it returns.
pub trait PdfaValidator: Send + Sync {
    fn info(&self) -> ValidatorInfo;

    /// Validates `pdf` against `flavour`; `Err` when no verdict could be reached.
    fn validate(&self, pdf: &[u8], flavour: PdfaFlavour) -> Result<PdfaVerdict>;
}

/// PDF/A declaration and validation evidence of one PDF.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PdfaEvidence {
    pub flavour: PdfaFlavour,
    pub result: PdfaResult,
    /// Present exactly when `result` is a verdict (`conforme` or `reprovado`).
    pub validator: Option<ValidatorInfo>,
    /// The validator's JSON report blob; present exactly with `validator`.
    pub report: Option<Artifact>,
}

impl PdfaEvidence {
    /// PDF/A declared by the converter, with no validator to prove it.
    pub fn not_validated(flavour: PdfaFlavour) -> Self {
        Self { flavour, result: PdfaResult::NaoValidado, validator: None, report: None }
    }

    /// PDF/A judged by `validator`, its report stored as `report`.
    pub fn validated(
        flavour: PdfaFlavour,
        validator: ValidatorInfo,
        compliant: bool,
        report: Artifact,
    ) -> Self {
        let result = if compliant { PdfaResult::Conforme } else { PdfaResult::Reprovado };
        Self { flavour, result, validator: Some(validator), report: Some(report) }
    }

    /// Content-addressed descriptor of a stored validation report.
    pub fn report_artifact(sha256: String, size_bytes: usize) -> Artifact {
        Artifact {
            path: format!("sha256/{sha256}.{PDFA_REPORT_EXTENSION}"),
            sha256,
            media_type: PDFA_REPORT_MEDIA_TYPE.into(),
            size_bytes,
        }
    }
}

/// What the interface needs to offer, or explain the absence of, "Gerar PDF/A".
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PdfaAvailability {
    /// Converter "Gerar PDF/A" uses; `None` when none exports PDF/A.
    pub converter: Option<ConverterKind>,
    /// Flavour that converter declares; present exactly with `converter`.
    pub flavour: Option<PdfaFlavour>,
    /// Why PDF/A is unavailable, or why it is not PDF/A-2b; points to LibreOffice.
    pub notice: Option<String>,
    pub validator: Option<ValidatorInfo>,
    /// Present exactly when `validator` is `None`.
    pub validator_notice: Option<String>,
}

impl PdfaAvailability {
    pub fn new(
        converters: &[Box<dyn PdfConverter>],
        validator: Option<&dyn PdfaValidator>,
    ) -> Self {
        let converter = pdfa_preferred(converters.iter().map(|c| c.info().kind));
        let notice = match converter {
            None => Some(NO_PDFA_CONVERTER_REASON),
            Some(ConverterKind::Word) => Some(WORD_ONLY_PDFA_NOTICE),
            Some(ConverterKind::LibreOffice) => None,
        };
        let validator = validator.map(PdfaValidator::info);
        Self {
            converter,
            flavour: converter.map(ConverterKind::pdfa_flavour),
            notice: notice.map(str::to_string),
            validator_notice: validator.is_none().then(|| NO_VALIDATOR_NOTICE.to_string()),
            validator,
        }
    }
}

/// LibreOffice first (it reaches PDF/A-2b), then Word (PDF/A-1b only).
fn pdfa_preferred(kinds: impl Iterator<Item = ConverterKind>) -> Option<ConverterKind> {
    kinds.max_by_key(|kind| kind.pdfa_flavour().part())
}

/// Picks the converter "Gerar PDF/A" uses: the one reaching the highest PDF/A part.
pub fn choose_for_pdfa(converters: Vec<Box<dyn PdfConverter>>) -> Result<Box<dyn PdfConverter>> {
    let kind = pdfa_preferred(converters.iter().map(|c| c.info().kind))
        .ok_or_else(|| CoreError::invalid(NO_PDFA_CONVERTER_REASON))?;
    Ok(converters.into_iter().find(|c| c.info().kind == kind).expect("preferred is present"))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::report_pdf::tests::fixed;

    pub(crate) struct FixedValidator;

    impl PdfaValidator for FixedValidator {
        fn info(&self) -> ValidatorInfo {
            ValidatorInfo::new(ValidatorKind::VeraPdf, "1.26.2")
        }
        fn validate(&self, _pdf: &[u8], _flavour: PdfaFlavour) -> Result<PdfaVerdict> {
            Ok(PdfaVerdict { compliant: true, report: b"{}".to_vec() })
        }
    }

    #[test]
    fn libreoffice_is_preferred_for_pdfa_2b() {
        let both = vec![fixed(ConverterKind::Word), fixed(ConverterKind::LibreOffice)];
        let availability = PdfaAvailability::new(&both, Some(&FixedValidator));
        assert_eq!(availability.converter, Some(ConverterKind::LibreOffice));
        assert_eq!(availability.flavour, Some(PdfaFlavour::Pdfa2b));
        assert!(availability.notice.is_none());
        assert_eq!(availability.validator.as_ref().map(|v| v.label.as_str()), Some("veraPDF"));
        assert!(availability.validator_notice.is_none());

        let chosen = choose_for_pdfa(both).expect("chosen");
        assert_eq!(chosen.info().kind, ConverterKind::LibreOffice);
    }

    #[test]
    fn word_alone_offers_pdfa_1b_and_points_to_libreoffice() {
        let availability = PdfaAvailability::new(&[fixed(ConverterKind::Word)], None);
        assert_eq!(availability.converter, Some(ConverterKind::Word));
        assert_eq!(availability.flavour, Some(PdfaFlavour::Pdfa1b));
        assert_eq!(availability.notice.as_deref(), Some(WORD_ONLY_PDFA_NOTICE));
        assert!(WORD_ONLY_PDFA_NOTICE.contains("PDF/A-1b"));
        assert!(WORD_ONLY_PDFA_NOTICE.contains("LibreOffice"));
        assert_eq!(availability.validator_notice.as_deref(), Some(NO_VALIDATOR_NOTICE));

        let chosen = choose_for_pdfa(vec![fixed(ConverterKind::Word)]).expect("chosen");
        assert_eq!(chosen.info().kind, ConverterKind::Word);
    }

    #[test]
    fn without_converter_pdfa_is_unavailable_with_its_reason() {
        let availability = PdfaAvailability::new(&[], None);
        assert_eq!(availability.converter, None);
        assert_eq!(availability.flavour, None);
        assert_eq!(availability.notice.as_deref(), Some(NO_PDFA_CONVERTER_REASON));
        assert!(NO_PDFA_CONVERTER_REASON.contains("LibreOffice"));
        assert!(matches!(
            choose_for_pdfa(Vec::new()).err(),
            Some(CoreError::Invalid(msg)) if msg == NO_PDFA_CONVERTER_REASON
        ));
    }

    #[test]
    fn stored_values_round_trip() {
        for flavour in [PdfaFlavour::Pdfa1b, PdfaFlavour::Pdfa2b] {
            assert_eq!(
                PdfaFlavour::from_parts(flavour.part(), flavour.level()).ok(),
                Some(flavour)
            );
            assert_eq!(serde_json::to_value(flavour).expect("json"), flavour.as_str());
        }
        assert!(PdfaFlavour::from_parts(3, "b").is_err());
        assert!(PdfaFlavour::from_parts(2, "u").is_err());
        for result in [PdfaResult::Conforme, PdfaResult::Reprovado, PdfaResult::NaoValidado] {
            assert_eq!(PdfaResult::parse(result.as_str()).ok(), Some(result));
            assert_eq!(serde_json::to_value(result).expect("json"), result.as_str());
        }
        assert!(PdfaResult::parse("valido").is_err());
        assert_eq!(ValidatorKind::parse("verapdf").ok(), Some(ValidatorKind::VeraPdf));
        assert!(ValidatorKind::parse("oxidize").is_err());
    }

    #[test]
    fn evidence_follows_the_verdict() {
        let report = PdfaEvidence::report_artifact("a".repeat(64), 10);
        assert_eq!(report.path, format!("sha256/{}.json", "a".repeat(64)));
        let info = FixedValidator.info();

        let ok = PdfaEvidence::validated(PdfaFlavour::Pdfa2b, info.clone(), true, report.clone());
        assert_eq!(ok.result, PdfaResult::Conforme);
        let rejected = PdfaEvidence::validated(PdfaFlavour::Pdfa2b, info, false, report);
        assert_eq!(rejected.result, PdfaResult::Reprovado);
        assert!(rejected.report.is_some());

        let declared = PdfaEvidence::not_validated(PdfaFlavour::Pdfa1b);
        assert_eq!(declared.result, PdfaResult::NaoValidado);
        assert!(declared.validator.is_none() && declared.report.is_none());
    }
}
