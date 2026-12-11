//! Versioned sources and canonical factor preparation, before any statistical calculation.
use crate::{EngineError, canonical::canonical_hash};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// Declared category of the observed prices and the attribute that converts unit and total.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum ValueCategory {
    #[serde(rename_all = "camelCase")]
    Total { base_key: String, currency_unit: String, base_unit: String },
    #[serde(rename_all = "camelCase")]
    Unit { base_key: String, currency_unit: String, base_unit: String },
}
/// Canonical projection of the prepared sample whose hash identifies it (`canonicalSampleHash`):
/// ordered elements with id, values, excluded, justification and source; texts only when present,
/// collectedAt and dataNature only when declared. Observed/base values and assignments stay out.
pub fn canonical_sample_projection(elements: &[CanonicalElement]) -> Value {
    Value::Array(
        elements
            .iter()
            .map(|element| {
                let mut row = json!({"id":element.id,"values":element.values,"excluded":element.excluded,
                    "justification":element.justification,"source":element.source});
                if !element.texts.is_empty() {
                    row["texts"] = json!(element.texts);
                }
                if let Some(value) = &element.collected_at {
                    row["collectedAt"] = json!(value);
                }
                if let Some(value) = &element.data_nature {
                    row["dataNature"] = json!(value);
                }
                row
            })
            .collect(),
    )
}
impl ValueCategory {
    /// Base attribute key, currency and base unit of the declared category.
    pub fn base(&self) -> Option<(&str, &str, &str)> {
        match self {
            Self::Total { base_key, currency_unit, base_unit }
            | Self::Unit { base_key, currency_unit, base_unit } => {
                Some((base_key, currency_unit, base_unit))
            }
        }
    }
    /// Modeled price unit and its complementary unit (total ↔ unit).
    pub fn units(&self) -> Option<(String, String)> {
        self.base().map(|(_, currency, base)| match self {
            Self::Total { .. } => (currency.into(), format!("{currency}/{base}")),
            Self::Unit { .. } => (format!("{currency}/{base}"), currency.into()),
        })
    }
    /// Category of the modeled price.
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Total { .. } => "total",
            Self::Unit { .. } => "unit",
        }
    }
    /// Complementary category and the operation that reaches it from the modeled one.
    pub fn complementary(&self) -> (&'static str, &'static str) {
        match self {
            Self::Total { .. } => ("unit", "divide_by_base"),
            Self::Unit { .. } => ("total", "multiply_by_base"),
        }
    }
    /// Complementary magnitude of `value` over a positive base; overflow and a non-zero value
    /// underflowing to zero are unavailable, never a fabricated zero.
    pub fn convert(&self, value: f64, base: f64) -> Option<f64> {
        let converted = match self {
            Self::Total { .. } => value / base,
            Self::Unit { .. } => value * base,
        };
        (converted.is_finite() && (value == 0.0 || converted != 0.0)).then_some(converted)
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Contract {
    pub version: String,
    pub sha256: String,
}
pub fn contract() -> Contract {
    let document: Value =
        serde_json::from_str(include_str!("../../../../protocols/urban-factor-sources/1.0.0.json"))
            .expect("bundled factor source protocol");
    let schemas: Value = serde_json::from_str(include_str!(
        "../../../../protocols/urban-factor-sources/schemas-1.0.0.json"
    ))
    .expect("bundled factor source schemas");
    Contract {
        version: "1.0.0".into(),
        sha256: canonical_hash(&json!({"protocol":document,"schemas":schemas}))
            .expect("finite protocol"),
    }
}
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Scope {
    Organization,
    Case,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Origin {
    TechnicalEntity,
    AuthorStudy,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Composition {
    AdditiveWithSeparateOffer,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum InputField {
    Numeric { unit: String, minimum: f64, maximum: f64 },
    Text { values: Vec<String> },
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CharacteristicField {
    pub key: String,
    pub minimum: f64,
    pub maximum: f64,
    pub input_field: Option<InputField>,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ApplicationField {
    pub characteristics: Vec<CharacteristicField>,
    pub typologies: Vec<String>,
    pub regions: Vec<String>,
    pub valid_from: String,
    pub valid_until: String,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EvidenceRef {
    pub appraisal_id: String,
    pub evidence_id: String,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SourceDocument {
    pub title: String,
    pub origin: Origin,
    pub author_entity: String,
    pub methodology: String,
    pub sampling: String,
    pub calculations: String,
    pub composition: Composition,
    pub application_field: ApplicationField,
    pub ascertained_at: String,
    pub reviewed_at: String,
    pub conditions: String,
    pub limitations: String,
    pub evidence_refs: Vec<EvidenceRef>,
}
impl SourceDocument {
    /// Missing declarations are pending; a declared but impossible date is invalid.
    pub fn validate(&self) -> Result<(), EngineError> {
        for value in [
            &self.ascertained_at,
            &self.reviewed_at,
            &self.application_field.valid_from,
            &self.application_field.valid_until,
        ] {
            if !value.is_empty() {
                date(value)?;
            }
        }
        for field in &self.application_field.characteristics {
            if !field.minimum.is_finite()
                || !field.maximum.is_finite()
                || field.minimum < 0.0
                || field.maximum <= 0.0
                || field.minimum > field.maximum
            {
                return Err(EngineError::Domain(
                    "Limites declarados do fator são inválidos.".into(),
                ));
            }
            if let Some(InputField::Numeric { minimum, maximum, .. }) = &field.input_field
                && (!minimum.is_finite() || !maximum.is_finite() || minimum > maximum)
            {
                return Err(EngineError::Domain("Domínio numérico do atributo é inválido.".into()));
            }
        }
        Ok(())
    }
}
pub fn date(value: &str) -> Result<(i32, u32, u32), EngineError> {
    let invalid = || EngineError::Domain("Declare data civil válida no formato AAAA-MM-DD.".into());
    let bytes = value.as_bytes();
    if bytes.len() != 10
        || bytes[4] != b'-'
        || bytes[7] != b'-'
        || bytes.iter().enumerate().any(|(position, character)| {
            position != 4 && position != 7 && !character.is_ascii_digit()
        })
    {
        return Err(invalid());
    }
    let year: i32 = value[..4].parse().map_err(|_| invalid())?;
    let month: u32 = value[5..7].parse().map_err(|_| invalid())?;
    let day: u32 = value[8..].parse().map_err(|_| invalid())?;
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => 0,
    };
    if year == 0 || day == 0 || day > days {
        return Err(invalid());
    }
    Ok((year, month, day))
}
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SourceRef {
    pub source_id: String,
    pub version: u32,
    pub hash: String,
}
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ApplicationState {
    Documented,
    Pending,
}
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ApplicationAssessment {
    pub state: ApplicationState,
    pub reasons: Vec<String>,
}
pub fn validate_source_document(document: &SourceDocument) -> Result<(), EngineError> {
    document.validate()
}
/// Assesses only declared documentation after the owner resolves the real evidence bytes.
/// This is not a test of scientific adequacy, coverage or professional qualification.
pub fn assess_application(document: &SourceDocument, snapshots: &[Value]) -> ApplicationAssessment {
    let mut reasons = Vec::new();
    for (label, value) in [
        ("autoria", &document.author_entity),
        ("metodologia", &document.methodology),
        ("amostragem", &document.sampling),
        ("cálculos", &document.calculations),
        ("apuração", &document.ascertained_at),
        ("revisão", &document.reviewed_at),
        ("condições", &document.conditions),
        ("limitações", &document.limitations),
        ("início do campo temporal", &document.application_field.valid_from),
        ("fim do campo temporal", &document.application_field.valid_until),
    ] {
        if value.trim().is_empty() {
            reasons.push(format!("Declaração de {label} ausente."));
        }
    }
    let field = &document.application_field;
    if field.characteristics.is_empty()
        || field
            .characteristics
            .iter()
            .any(|item| item.key.trim().is_empty() || item.input_field.is_none())
    {
        reasons.push("Domínio dos atributos tratados não foi documentado.".into());
    }
    if field.regions.is_empty() || field.regions.iter().any(|value| value.trim().is_empty()) {
        reasons.push("Abrangência regional não foi documentada.".into());
    }
    if field.typologies.is_empty() || field.typologies.iter().any(|value| value.trim().is_empty()) {
        reasons.push("Tipologias de aplicação não foram documentadas.".into());
    }
    if document.evidence_refs.is_empty()
        || document.evidence_refs.iter().any(|reference| {
            !snapshots.iter().any(|snapshot| {
                snapshot["id"].as_str() == Some(reference.evidence_id.as_str())
                    && snapshot["appraisalId"].as_str() == Some(reference.appraisal_id.as_str())
                    && snapshot["artifact"]["sha256"].as_str().is_some_and(valid_hash)
            })
        })
    {
        reasons.push("Evidências documentais da fonte não estão integralmente vinculadas.".into());
    }
    if reasons.is_empty() {
        ApplicationAssessment { state: ApplicationState::Documented,
            reasons: vec!["Campo declarado e conteúdo documental rastreável; suficiência científica e garantia inferencial não estabelecidas.".into()] }
    } else {
        ApplicationAssessment { state: ApplicationState::Pending, reasons }
    }
}
pub fn valid_hash(value: &str) -> bool {
    value.len() == 64
        && value.bytes().all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ScientificStatus {
    NotEstablished,
}
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ScientificQualification {
    pub status: ScientificStatus,
    pub reasons: Vec<String>,
}
impl ScientificQualification {
    pub fn not_established() -> Self {
        Self { status: ScientificStatus::NotEstablished, reasons: vec![
            "Rastreabilidade e campo declarado não comprovam qualificação científica da fonte, da família ou do caso.".into()
        ] }
    }
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SourceVersion {
    pub source_id: String,
    pub version: u32,
    pub scope: Scope,
    pub appraisal_id: Option<String>,
    pub document: SourceDocument,
    pub evidence_snapshots: Vec<Value>,
    pub actor_id: String,
    pub recorded_at: String,
    pub hash: String,
    pub application: ApplicationAssessment,
    pub scientific_qualification: ScientificQualification,
}
impl SourceVersion {
    pub fn publication(&self) -> Value {
        json!({"sourceId":self.source_id,"version":self.version,"scope":self.scope,
            "appraisalId":self.appraisal_id,"document":self.document,"evidenceSnapshots":self.evidence_snapshots,
            "actorId":self.actor_id,"recordedAt":self.recorded_at})
    }
    pub fn publication_hash(&self) -> Result<String, EngineError> {
        canonical_hash(&self.publication()).map_err(EngineError::Canonicalization)
    }
    pub fn verify(&self) -> Result<(), EngineError> {
        self.document.validate()?;
        if self.publication_hash()? != self.hash {
            return Err(EngineError::Domain(
                "A versão da fonte diverge do hash de publicação.".into(),
            ));
        }
        if self.application.state
            != assess_application(&self.document, &self.evidence_snapshots).state
        {
            return Err(EngineError::Domain(
                "Avaliação documental diverge das declarações e evidências da fonte.".into(),
            ));
        }
        Ok(())
    }
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ReferenceKind {
    AppraisedProperty,
    ParadigmSituation,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Paradigm {
    pub id: String,
    pub designation: String,
    pub values: BTreeMap<String, f64>,
    pub texts: BTreeMap<String, String>,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReferenceConfiguration {
    pub kind: ReferenceKind,
    pub justification: String,
    pub paradigm: Option<Paradigm>,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ContextKeys {
    pub typology_key: String,
    pub region_key: String,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Offer {
    pub value: f64,
    pub justification: String,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Factor {
    pub characteristic_key: String,
    pub value: f64,
    pub source_ref: SourceRef,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Assignment {
    pub element_id: String,
    pub offer: Offer,
    pub factors: Vec<Factor>,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Configuration {
    pub contract: Contract,
    pub subject_id: String,
    pub reference: ReferenceConfiguration,
    pub context_keys: ContextKeys,
    pub assignments: Vec<Assignment>,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FrozenReference {
    pub kind: ReferenceKind,
    pub id: String,
    pub designation: String,
    pub values: BTreeMap<String, f64>,
    pub texts: BTreeMap<String, String>,
    pub justification: String,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PriceBasis {
    pub dependent_key: String,
    pub label: String,
    pub unit: String,
    pub category: ValueCategory,
    pub base_label: String,
    pub reference_base: f64,
    pub source: String,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalElement {
    pub id: String,
    pub observed_value: Option<f64>,
    pub values: BTreeMap<String, f64>,
    pub texts: BTreeMap<String, String>,
    pub data_nature: Option<String>,
    pub collected_at: Option<String>,
    pub source: String,
    pub excluded: bool,
    pub justification: String,
    pub base_value: Option<f64>,
    pub assignment: Option<Assignment>,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Preparation {
    pub subject_id: String,
    pub reference_date: String,
    pub reference: FrozenReference,
    pub context_keys: ContextKeys,
    pub price_basis: PriceBasis,
    pub canonical_sample_hash: String,
    pub elements: Vec<CanonicalElement>,
    pub source_versions: Vec<SourceVersion>,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub sources_contract: Contract,
    pub preparation: Preparation,
}
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Eligibility {
    pub homogenization: bool,
    pub precision: bool,
    pub adoption: bool,
    pub reasons: Vec<String>,
}
impl Eligibility {
    fn preparation() -> Self {
        Self { homogenization: false, precision: false, adoption: false,
            reasons: vec!["Preparação de fontes e amostra; cálculo, precisão e adoção não são produzidos por este contrato.".into()] }
    }
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PreparedResult {
    pub sources_contract: Contract,
    pub engine_version: String,
    pub input_hash: String,
    pub subject_property_id: String,
    pub classification: String,
    pub preparation: Preparation,
    #[serde(rename = "scientificQualification")]
    pub scientific_qualification: ScientificQualification,
    pub eligibility: Eligibility,
}
pub fn prepare(wire: &Value) -> Result<Request, EngineError> {
    let request = Request::deserialize(wire)?;
    validate_sources(&request.sources_contract, &request.preparation.source_versions)?;
    Ok(request)
}
pub(crate) fn validate_sources(
    reference: &Contract,
    versions: &[SourceVersion],
) -> Result<(), EngineError> {
    if *reference != contract() {
        return Err(EngineError::Domain("Contrato de fontes de fatores desconhecido.".into()));
    }
    for source in versions {
        source.verify()?;
    }
    Ok(())
}
pub(crate) fn execute(request: &Request, wire: Value) -> Result<Value, EngineError> {
    let input_hash = canonical_hash(&wire).map_err(EngineError::Canonicalization)?;
    let mut result = wire;
    let fields = result.as_object_mut().expect("prepared source command object");
    fields.insert("sources_contract".into(), json!(request.sources_contract));
    fields.insert("engine_version".into(), json!("2.0.0"));
    fields.insert("input_hash".into(), json!(input_hash));
    fields.insert("subject_property_id".into(), json!(request.preparation.subject_id));
    fields.insert("classification".into(), json!("source_preparation"));
    fields.insert(
        "scientificQualification".into(),
        json!(ScientificQualification::not_established()),
    );
    fields.insert("eligibility".into(), json!(Eligibility::preparation()));
    Ok(result)
}
pub fn recognize(wire: &Value) -> Result<PreparedResult, EngineError> {
    let result = PreparedResult::deserialize(wire)?;
    let input =
        json!({"sources_contract":wire["sources_contract"],"preparation":wire["preparation"]});
    let request = prepare(&input)?;
    if execute(&request, input)? != *wire {
        return Err(EngineError::Domain(
            "Preparação diverge de sua identidade e limites congelados.".into(),
        ));
    }
    Ok(result)
}
