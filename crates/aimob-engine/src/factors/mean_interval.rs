//! Own IC80 of the mean. Contract 1.1.0 (#47) qualifies the family inside the studied scope and
//! opens central market-value adoption there; outside it, and for every 1.0.0 result, the
//! interval stays evidence with its named reasons.
use super::{
    homogenization, mean_interval_numerics as numerics,
    source_contract::{Contract, Preparation, ScientificQualification},
};
use crate::{EngineError, canonical::canonical_hash};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// The two published contracts: 1.0.0 is history read as prior to the qualification, 1.1.0 is
/// the current one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Version {
    Historical,
    Current,
}
impl Version {
    fn number(self) -> &'static str {
        match self {
            Self::Historical => "1.0.0",
            Self::Current => "1.1.0",
        }
    }
    fn producer(self) -> &'static str {
        match self {
            Self::Historical => "4.0.0",
            Self::Current => "4.1.0",
        }
    }
}
fn protocol(version: Version) -> Value {
    serde_json::from_str(match version {
        Version::Historical => {
            include_str!("../../../../protocols/urban-factor-mean-interval/1.0.0.json")
        }
        Version::Current => {
            include_str!("../../../../protocols/urban-factor-mean-interval/1.1.0.json")
        }
    })
    .expect("bundled mean interval protocol")
}
fn schemas(version: Version) -> Value {
    serde_json::from_str(match version {
        Version::Historical => {
            include_str!("../../../../protocols/urban-factor-mean-interval/schemas-1.0.0.json")
        }
        Version::Current => {
            include_str!("../../../../protocols/urban-factor-mean-interval/schemas-1.1.0.json")
        }
    })
    .expect("bundled mean interval schemas")
}
fn contract_of(version: Version) -> Contract {
    Contract {
        version: version.number().into(),
        sha256: canonical_hash(&json!({"protocol":protocol(version),"schemas":schemas(version)}))
            .expect("finite mean interval contract"),
    }
}
/// Current contract: new executions name this one.
pub fn contract() -> Contract {
    contract_of(Version::Current)
}
/// Contract 1.0.0, recognized only to read results sealed before the qualification.
pub fn historical_contract() -> Contract {
    contract_of(Version::Historical)
}
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FamilyRef {
    pub family_id: String,
    pub family_version: String,
    pub family_hash: String,
}
fn family_of(version: Version) -> FamilyRef {
    FamilyRef {
        family_id: "student-mean-ic80-candidate".into(),
        family_version: version.number().into(),
        family_hash: canonical_hash(&protocol(version)["family"]).expect("finite family"),
    }
}
pub fn family_ref() -> FamilyRef {
    family_of(Version::Current)
}
pub fn historical_family_ref() -> FamilyRef {
    family_of(Version::Historical)
}
/// The qualification study of the family: scope, coverage and the independent quantile oracle.
pub fn study() -> Value {
    serde_json::from_str(include_str!(
        "../../../../protocols/urban-factor-mean-interval/qualification-study-1.0.0.json"
    ))
    .expect("bundled qualification study")
}
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StudyRef {
    pub study_id: String,
    pub study_version: String,
    pub study_hash: String,
}
pub fn study_ref() -> StudyRef {
    let study = study();
    StudyRef {
        study_id: study["studyId"].as_str().expect("study id").into(),
        study_version: study["studyVersion"].as_str().expect("study version").into(),
        study_hash: canonical_hash(&study).expect("finite study"),
    }
}
/// The Student quantile t(0.90; n-1) of the family for `count` prices; `None` outside the
/// operational domain n3..20000. Public so the study can confront it with its oracle.
pub fn ic80_quantile(count: usize) -> Option<f64> {
    numerics::quantile(count)
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FactRef {
    pub id: String,
    pub hash: String,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CurrentHead {
    pub appraisal_id: String,
    pub revision: i32,
    pub document_hash: String,
    pub canonical_sample_hash: String,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Scope {
    pub current_head: CurrentHead,
    pub act_refs: Vec<FactRef>,
    pub receipt_refs: Vec<FactRef>,
    pub factor_treatment: String,
    /// Sanitation trajectory the runtime compiled for 1.1.0; absent in 1.0.0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sanitation: Option<Sanitation>,
}
/// One current exclusion and the F4 act that confirmed it.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Exclusion {
    pub element_id: String,
    pub act_id: String,
    pub act_hash: String,
}
/// Why a sanitation trajectory falls outside the studied scope; only the runtime sees the acts,
/// receipts and revisions that name it.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SanitationReason {
    LegacyIcCriterion,
    ExclusionWithoutAct,
    ReintroductionWithoutNewAnalysis,
    StalePreview,
}
impl SanitationReason {
    fn code(self) -> &'static str {
        match self {
            Self::LegacyIcCriterion => "legacy_ic_criterion",
            Self::ExclusionWithoutAct => "exclusion_without_act",
            Self::ReintroductionWithoutNewAnalysis => "reintroduction_without_new_analysis",
            Self::StalePreview => "stale_preview",
        }
    }
}
/// The sanitation of the current sample as the scope declares it.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(
    tag = "kind",
    rename_all = "snake_case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum Sanitation {
    /// No current exclusion and no reintroduction pending a new analysis.
    None,
    /// Every current exclusion is an F4 act confirmed in a consecutive prefix of a Chauvenet
    /// preview, over the sample and factors still current.
    ChauvenetConfirmedPrefix { exclusions: Vec<Exclusion> },
    /// The trajectory the result cannot be qualified over, with the elements that show it.
    OutOfScope { reason: SanitationReason, element_ids: Vec<String> },
}
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub sources_contract: Contract,
    pub homogenization_contract: Contract,
    pub mean_interval_contract: Contract,
    pub family_ref: FamilyRef,
    pub scope: Scope,
    pub preparation: Preparation,
    pub attribute_units: BTreeMap<String, String>,
    pub text_keys: Vec<String>,
}
fn invalid(message: &str) -> EngineError {
    EngineError::Domain(message.into())
}
fn hash(value: &Value) -> Result<String, EngineError> {
    canonical_hash(value).map_err(EngineError::Canonicalization)
}
fn input(wire: &Value) -> Value {
    json!({"sources_contract":wire["sources_contract"],"homogenization_contract":wire["homogenization_contract"],"preparation":wire["preparation"],"attribute_units":wire["attribute_units"],"text_keys":wire["text_keys"]})
}
fn digest(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
}
fn uuid(value: &str) -> bool {
    value.len() == 36
        && value.bytes().enumerate().all(|(index, c)| {
            if [8, 13, 18, 23].contains(&index) {
                c == b'-'
            } else {
                c.is_ascii_digit() || (b'a'..=b'f').contains(&c)
            }
        })
}
fn validate_objects(wire: &Value) -> Result<(), EngineError> {
    if !wire.is_object()
        || [
            "sources_contract",
            "homogenization_contract",
            "mean_interval_contract",
            "family_ref",
            "scope",
            "preparation",
            "attribute_units",
        ]
        .iter()
        .any(|field| !wire[*field].is_object())
        || !wire["scope"]["currentHead"].is_object()
    {
        return Err(invalid("Contratos, família, scope e preparação F5 exigem objetos JSON."));
    }
    for field in ["actRefs", "receiptRefs"] {
        let refs = wire["scope"][field]
            .as_array()
            .ok_or_else(|| invalid("Refs F5 exigem arrays de objetos."))?;
        if refs.iter().any(|reference| !reference.is_object()) {
            return Err(invalid("Ref F5 exige objeto; sequência não é normalizada."));
        }
    }
    let preparation = &wire["preparation"];
    for field in ["reference", "contextKeys", "priceBasis"] {
        require_object(&preparation[field])?;
    }
    require_object(&preparation["priceBasis"]["category"])?;
    for element in object_items(&preparation["elements"])? {
        if let Some(assignment) = element.get("assignment").filter(|value| !value.is_null()) {
            require_object(assignment)?;
            require_object(&assignment["offer"])?;
            for factor in object_items(&assignment["factors"])? {
                require_object(&factor["sourceRef"])?;
            }
        }
    }
    for source in object_items(&preparation["sourceVersions"])? {
        for field in ["document", "application", "scientificQualification"] {
            require_object(&source[field])?;
        }
        let document = &source["document"];
        let field = &document["applicationField"];
        require_object(field)?;
        for characteristic in object_items(&field["characteristics"])? {
            if let Some(input) = characteristic.get("inputField").filter(|value| !value.is_null()) {
                require_object(input)?;
            }
        }
        object_items(&document["evidenceRefs"])?;
    }
    Ok(())
}
fn require_object(value: &Value) -> Result<(), EngineError> {
    value.is_object().then_some(()).ok_or_else(|| {
        invalid("Preparação F5 exige objetos nomeados; sequências não são normalizadas.")
    })
}
fn object_items(value: &Value) -> Result<&[Value], EngineError> {
    let items = value.as_array().ok_or_else(|| invalid("Preparação F5 exige array de objetos."))?;
    for item in items {
        require_object(item)?;
    }
    Ok(items)
}
/// The contract version a selection names; contract and family must be of the same version.
pub fn validate_selection(
    selected: &Contract,
    family: &FamilyRef,
    f2: &Contract,
) -> Result<Version, EngineError> {
    if *f2 == homogenization::contract() {
        for version in [Version::Current, Version::Historical] {
            if *selected == contract_of(version) && *family == family_of(version) {
                return Ok(version);
            }
        }
    }
    Err(invalid("Contrato/família F5 desconhecidos ou homogeneização histórica."))
}
fn validate_sanitation(
    scope: &Scope,
    preparation: &Preparation,
    version: Version,
) -> Result<(), EngineError> {
    let excluded: BTreeSet<&str> = preparation
        .elements
        .iter()
        .filter(|element| element.excluded)
        .map(|element| element.id.as_str())
        .collect();
    let consistent = match (version, &scope.sanitation) {
        (Version::Historical, None) => scope.factor_treatment == "not_established",
        (Version::Current, Some(sanitation)) => {
            scope.factor_treatment == "engine_assessed"
                && match sanitation {
                    Sanitation::None => excluded.is_empty(),
                    Sanitation::ChauvenetConfirmedPrefix { exclusions } => {
                        let mut ids = BTreeSet::new();
                        !exclusions.is_empty()
                            && exclusions.iter().all(|exclusion| {
                                ids.insert(exclusion.element_id.as_str())
                                    && scope.act_refs.iter().any(|reference| {
                                        reference.id == exclusion.act_id
                                            && reference.hash == exclusion.act_hash
                                    })
                            })
                            && ids == excluded
                    }
                    Sanitation::OutOfScope { element_ids, .. } => {
                        let ids: BTreeSet<&str> = element_ids.iter().map(String::as_str).collect();
                        ids.len() == element_ids.len()
                            && element_ids.iter().all(|id| {
                                preparation.elements.iter().any(|element| element.id == *id)
                            })
                    }
                }
        }
        _ => false,
    };
    if !consistent {
        return Err(invalid(
            "Saneamento do scope F5 diverge da amostra atual, dos atos ou do contrato.",
        ));
    }
    Ok(())
}
fn validate_scope(scope: &Scope, sample_hash: &str) -> Result<(), EngineError> {
    let head = &scope.current_head;
    if !uuid(&head.appraisal_id)
        || head.revision < 1
        || !digest(&head.document_hash)
        || head.canonical_sample_hash != sample_hash
    {
        return Err(invalid("Scope F5 diverge do head ou da amostra canônica."));
    }
    for refs in [&scope.act_refs, &scope.receipt_refs] {
        let mut ids = BTreeSet::new();
        if refs.len() > 100000
            || refs.iter().any(|reference| {
                !uuid(&reference.id) || !digest(&reference.hash) || !ids.insert(&reference.id)
            })
        {
            return Err(invalid("Refs F5 inválidas, repetidas ou fora do budget documental."));
        }
    }
    Ok(())
}
pub fn prepare(wire: &Value) -> Result<Request, EngineError> {
    validate_objects(wire)?;
    let request = Request::deserialize(wire)?;
    let version = validate_selection(
        &request.mean_interval_contract,
        &request.family_ref,
        &request.homogenization_contract,
    )?;
    validate_scope(&request.scope, &request.preparation.canonical_sample_hash)?;
    validate_sanitation(&request.scope, &request.preparation, version)?;
    homogenization::prepare(&input(wire))?;
    Ok(request)
}
/// Eligibility of a 1.0.0 result: never precision, adoption or conclusion.
fn historical_eligibility() -> Value {
    json!({"precision":false,"pointAdoption":false,"intervalAdoption":false,"reportConclusion":false,"reasons":["IC80 candidato sem qualificação efetiva do procedimento/fatores/fontes e trajetória; adoção pontual e intervalar bloqueadas.","Refs vazias não comprovam ausência de seleção; declaração/credencial/assinatura não conferem cobertura."]})
}
const CONDITIONAL_COVERAGE: &str = "Cobertura condicional: a amostra foi saneada por Chauvenet com atos confirmados um a um; exclusões na mesma amostra afastam a cobertura nominal de 80% do IC.";
/// The 1.1.0 assessment of the studied scope: the named reasons that keep the result as
/// evidence, or the coverage under which the family is qualified.
struct Assessment {
    out_of_scope: Vec<&'static str>,
    coverage: Option<&'static str>,
}
fn assess(wire: &Value, calculated: &Value) -> Assessment {
    let preparation = &wire["preparation"];
    let mut out = Vec::new();
    if preparation["reference"]["kind"] != "appraised_property" {
        out.push("paradigm_without_correspondence");
    }
    let sources = preparation["sourceVersions"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    let estimated = preparation["elements"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|element| element["excluded"] == false)
        .flat_map(|element| element["assignment"]["factors"].as_array().into_iter().flatten())
        .any(|factor| {
            let reference = &factor["sourceRef"];
            sources.iter().any(|source| {
                source["sourceId"] == reference["sourceId"]
                    && source["version"] == reference["version"]
                    && source["hash"] == reference["hash"]
                    && source["scope"] == "case"
                    && source["document"]["origin"] == "author_study"
            })
        });
    if estimated {
        out.push("factors_estimated_in_sample");
    }
    let sanitation = &wire["scope"]["sanitation"];
    if sanitation["kind"] == "out_of_scope" {
        out.push(
            serde_json::from_value::<SanitationReason>(sanitation["reason"].clone())
                .map(SanitationReason::code)
                .unwrap_or("exclusion_without_act"),
        );
    }
    match calculated["state"].as_str() {
        Some("computed_limited") => {}
        Some("degenerate") => out.push("degenerate_dispersion"),
        _ => out.push("interval_unavailable"),
    }
    let coverage = out.is_empty().then(|| {
        if sanitation["kind"] == "chauvenet_confirmed_prefix" { "conditional" } else { "nominal" }
    });
    Assessment { out_of_scope: out, coverage }
}
/// Scientific qualification, eligibility and precision of a 1.1.0 result.
fn qualify(wire: &Value, calculated: &mut Value) -> (Value, Value, bool) {
    let assessment = assess(wire, calculated);
    let study = study();
    let qualified = assessment.coverage.is_some();
    let reasons: Vec<String> = if qualified {
        vec!["IC80 qualificado no escopo do estudo da família: fatores externos e fixos, com proveniência e no campo de aplicação; referência no próprio avaliando; amostra sem exclusões ou saneada por Chauvenet com atos F4 confirmados.".into()]
    } else {
        assessment
            .out_of_scope
            .iter()
            .map(|code| study["outOfScope"][code].as_str().unwrap_or(code).to_owned())
            .collect()
    };
    let limitations: Vec<&str> = if assessment.coverage == Some("conditional") {
        vec![CONDITIONAL_COVERAGE]
    } else {
        vec![]
    };
    let qualification = json!({
        "status": if qualified { "qualified_in_scope" } else { "not_established" },
        "familyRef": family_ref(), "studyRef": study_ref(), "coverage": assessment.coverage,
        "outOfScope": assessment.out_of_scope, "limitations": limitations, "reasons": reasons,
    });
    let eligibility_reasons: Vec<String> = if qualified {
        vec!["Adoção central de valor de mercado: pontual igual a C; intervalar com I e B separados e I∩B sem cobertura herdada. Preço, IP e arbitramento seguem recusados.".into()]
    } else {
        reasons.clone()
    };
    let eligibility = json!({"precision":qualified,"pointAdoption":qualified,
        "intervalAdoption":qualified,"reportConclusion":qualified,"reasons":eligibility_reasons});
    if qualified {
        let grade = calculated["precision"]["candidateGrade"].clone();
        calculated["precision"] = json!({"state":"qualified","candidateGrade":grade,
            "qualifiedGrade":grade,"referenceId":"NBR2-9.3-Table5",
            "reason":"Grau pela largura original de I; a interseção I∩B nunca melhora a precisão."});
    }
    (qualification, eligibility, qualified)
}
fn number(value: Option<f64>, reason: &str) -> Value {
    match value.filter(|value| value.is_finite()) {
        Some(value) => json!({"state":"computed","value":value,"reason":null}),
        None => json!({"state":"unavailable","value":null,"reason":reason}),
    }
}
fn interval(bounds: Option<(f64, f64)>, reason: &str) -> Value {
    match bounds.filter(|(lower, upper)| lower.is_finite() && upper.is_finite() && lower <= upper) {
        Some((lower, upper)) => {
            json!({"state":"computed","lower":lower,"upper":upper,"reason":null})
        }
        None => json!({"state":"unavailable","lower":null,"upper":null,"reason":reason}),
    }
}
/// The sealed profile the homogenization evidence published; its 8.2.1.5 field and Table 5 are
/// the only normative limits the candidate reads.
fn sealed_profile(
    evidence: &Value,
) -> Result<(crate::normative::ArbitrationRule, Value), EngineError> {
    let profile =
        crate::normative::resolve_reference(&evidence["normativeComponents"]["profile"], None)
            .map_err(EngineError::Domain)?;
    let arbitration =
        crate::normative::ArbitrationRule::read(&profile).map_err(EngineError::Domain)?;
    Ok((arbitration, profile))
}
fn calculate(evidence: &Value) -> Result<Value, EngineError> {
    let (arbitration, profile) = sealed_profile(evidence)?;
    let ids = evidence["analysis"]["activeIds"].as_array().expect("recognized F2 active IDs");
    let count = ids.len();
    let available = evidence["homogenization"]["state"] == "computed";
    let values: Vec<f64> = if available {
        evidence["homogenization"]["elements"]
            .as_array()
            .expect("F2 rows")
            .iter()
            .map(|row| row["homogenizedValue"].as_f64().expect("computed finite F2 price"))
            .collect()
    } else {
        Vec::new()
    };
    let stats = numerics::statistics(&values);
    let quantile = if available { numerics::quantile(count) } else { None };
    let half = stats.deviation.filter(|value| *value > 0.0).zip(quantile).and_then(|(s, q)| {
        let ordinary = q * s / (count as f64).sqrt();
        let value = if ordinary.is_finite() && ordinary > 0.0 {
            ordinary
        } else {
            (q / (count as f64).sqrt()) * s
        };
        (value.is_finite() && value > 0.0).then_some(value)
    });
    let bounds = stats.mean.zip(half).and_then(|(center, half)| {
        let lower = center - half;
        let upper = center + half;
        (lower.is_finite() && upper.is_finite() && lower < upper).then_some((lower, upper))
    });
    let band = stats.mean.and_then(|center| {
        let field = arbitration.field(center).ok()?;
        (field.low.is_finite()
            && field.high.is_finite()
            && field.low > 0.0
            && field.low < field.high)
            .then_some((field.low, field.high))
    });
    let intersection = bounds.zip(band).and_then(|((lower, upper), (bl, bu))| {
        let lower = lower.max(bl);
        let upper = upper.min(bu);
        (lower <= upper).then_some((lower, upper))
    });
    let width = bounds.zip(stats.mean).and_then(|((lower, upper), center)| {
        let ordinary = 100.0 * (upper - lower) / center;
        let value = if ordinary.is_finite() && ordinary > 0.0 {
            ordinary
        } else {
            100.0 * (upper / center - lower / center)
        };
        (value.is_finite() && value > 0.0).then_some(value)
    });
    let state = if !available {
        "input_unavailable"
    } else if count < 3 {
        "insufficient"
    } else if quantile.is_none() {
        "numerically_unavailable"
    } else if stats.deviation == Some(0.0) {
        "degenerate"
    } else if bounds.is_none() || width.is_none() || band.is_none() || intersection.is_none() {
        "numerically_unavailable"
    } else {
        "computed_limited"
    };
    let reason = match state {
        "input_unavailable" => "Homogeneização indisponível; nenhum preço/intervalo imputado.",
        "insufficient" => "Domínio operacional exige n3..20000; tamanho não qualifica a amostra.",
        "degenerate" => {
            "Preços constantes/s0; IC elegível não estabelecido, sem intervalo zero fabricado."
        }
        _ => "Componente não representável ou fora do domínio; sem clipping/zero fabricado.",
    };
    let mut candidate = interval(bounds, reason);
    candidate["nominalConfidence"] = json!(0.8);
    candidate["estimand"] = json!("arithmetic_mean_in_declared_reference");
    let mut intersection = interval(intersection, reason);
    intersection["inheritsCoverage"] = json!(false);
    let grade = match width {
        Some(value) => Some(
            crate::normative::precision_grade(&profile, value)
                .map_err(EngineError::Domain)?
                .unwrap_or("not_enquadrado"),
        ),
        None => None,
    };
    let reference = &evidence["preparation"]["reference"];
    Ok(json!({"state":state,"count":count,"activeIds":ids,
        "center":number(stats.mean,reason),"sampleVariance":number(stats.variance,"Variância amostral ausente, perdida ou não representável."),"sampleStandardDeviation":number(stats.deviation,"Dispersão amostral ausente, perdida ou não representável."),
        "degreesOfFreedom":number((count>=2).then_some(count.saturating_sub(1) as f64),"Graus de liberdade amostrais indisponíveis."),"quantile":number(quantile,"Quantil IC80 fora do domínio n3..20000 ou não representável."),"halfWidth":number(half,reason),"candidateInterval":candidate,"profileBand":interval(band,"Campo B não representável; não substitui o IC."),"intersection":intersection,"originalRelativeWidthPercent":number(width,reason),
        "precision":{"state":"not_qualified","candidateGrade":grade,"qualifiedGrade":null,"referenceId":"NBR2-9.3-Table5","reason":"Largura original candidata não estabelece precisão qualificada; acima50 não enquadra, motivo não fabrica grau."},
        "foundation":{"state":"pending","actualGrade":null,"favorableCeiling":null,"quantitativeComponents":evidence["normativeComponents"],"documentaryEvidence":"not_resolved_by_engine","reason":"Tabelas3/4 exigem itens/evidências/revisão reais; nenhuma pendência recebe condição favorável ou grau final."},
        "target":{"reference":reference,"priceBasis":evidence["preparation"]["priceBasis"],"correspondence":if reference["kind"]=="appraised_property" {"declared_same_property"}else{"unqualified_paradigm"},"conversion":"not_performed","reason":"Matemática na referência declarada; passagem paradigma/avaliando e conversão exigem contrato/evidência próprios, sem inversão presumida."}}))
}
/// The published outcome of one version over the calculated components: classification,
/// qualification, eligibility and the (possibly qualified) components.
fn outcome(version: Version, wire: &Value, mut calculated: Value) -> (Value, Value, Value, Value) {
    match version {
        Version::Historical => (
            json!("limited_mean_interval"),
            calculated,
            json!(ScientificQualification::not_established()),
            historical_eligibility(),
        ),
        Version::Current => {
            let (qualification, eligibility, qualified) = qualify(wire, &mut calculated);
            let classification =
                if qualified { "qualified_mean_interval" } else { "limited_mean_interval" };
            (json!(classification), calculated, qualification, eligibility)
        }
    }
}
pub fn execute(request: Request, mut wire: Value) -> Result<Value, EngineError> {
    let input_hash = hash(&wire)?;
    let subject = request.preparation.subject_id.clone();
    let version = validate_selection(
        &request.mean_interval_contract,
        &request.family_ref,
        &request.homogenization_contract,
    )?;
    drop(request);
    let mut f2_wire = input(&wire);
    let f2_request = homogenization::prepare(&f2_wire)?;
    f2_wire = homogenization::execute(&f2_request, f2_wire)?;
    drop(f2_request);
    let (classification, calculated, qualification, eligibility) =
        outcome(version, &wire, calculate(&f2_wire)?);
    let fields = wire.as_object_mut().expect("validated F5 object");
    fields.insert("engine_version".into(), json!(version.producer()));
    fields.insert("input_hash".into(), json!(input_hash));
    fields.insert("subject_property_id".into(), json!(subject));
    fields.insert("classification".into(), classification);
    fields.insert("homogenizationEvidence".into(), f2_wire);
    fields.insert("meanInterval".into(), calculated);
    fields.insert("scientificQualification".into(), qualification);
    fields.insert("eligibility".into(), eligibility);
    Ok(wire)
}
/// The interval the adoption reads: the IC80 I, the field B and the admissible I∩B.
#[derive(Clone, Copy, Debug)]
pub struct Bounds {
    pub lower: f64,
    pub upper: f64,
}
/// What a qualified 1.1.0 result opens to central market-value adoption.
#[derive(Clone, Debug)]
pub struct Qualified {
    pub center: f64,
    pub interval: Bounds,
    pub band: Bounds,
    pub intersection: Bounds,
    pub count: usize,
}
#[derive(Clone, Debug)]
pub struct ResultMeaning {
    pub subject_property_id: String,
    /// `Some` only for a 1.1.0 result inside the studied scope.
    pub qualified: Option<Qualified>,
    /// The named reasons when the result stays evidence.
    pub reasons: Vec<String>,
}
fn bounds(component: &Value) -> Option<Bounds> {
    Some(Bounds { lower: component["lower"].as_f64()?, upper: component["upper"].as_f64()? })
}
fn qualified(wire: &Value) -> Option<Qualified> {
    if wire["eligibility"]["pointAdoption"] != true {
        return None;
    }
    let mean = &wire["meanInterval"];
    Some(Qualified {
        center: mean["center"]["value"].as_f64()?,
        interval: bounds(&mean["candidateInterval"])?,
        band: bounds(&mean["profileBand"])?,
        intersection: bounds(&mean["intersection"])?,
        count: mean["count"].as_u64()? as usize,
    })
}
pub fn recognize(wire: &Value) -> Result<ResultMeaning, EngineError> {
    const FIELDS: [&str; 16] = [
        "sources_contract",
        "homogenization_contract",
        "mean_interval_contract",
        "family_ref",
        "scope",
        "preparation",
        "attribute_units",
        "text_keys",
        "engine_version",
        "input_hash",
        "subject_property_id",
        "classification",
        "homogenizationEvidence",
        "meanInterval",
        "scientificQualification",
        "eligibility",
    ];
    let inconsistent =
        || invalid("IC80 candidato diverge de sua identidade, componentes ou limites congelados.");
    let object = wire.as_object().ok_or_else(inconsistent)?;
    if object.len() != FIELDS.len() || object.keys().any(|key| !FIELDS.contains(&key.as_str())) {
        return Err(inconsistent());
    }
    validate_objects(wire)?;
    let selected: Contract = Contract::deserialize(&wire["mean_interval_contract"])?;
    let family = FamilyRef::deserialize(&wire["family_ref"])?;
    let f2 = Contract::deserialize(&wire["homogenization_contract"])?;
    let scope = Scope::deserialize(&wire["scope"])?;
    let version = validate_selection(&selected, &family, &f2)?;
    let preparation = Preparation::deserialize(&wire["preparation"])?;
    validate_scope(&scope, &preparation.canonical_sample_hash)?;
    validate_sanitation(&scope, &preparation, version)?;
    drop(preparation);
    let evidence = &wire["homogenizationEvidence"];
    for field in [
        "sources_contract",
        "homogenization_contract",
        "preparation",
        "attribute_units",
        "text_keys",
    ] {
        if wire.get(field) != evidence.get(field) {
            return Err(inconsistent());
        }
    }
    {
        let mut input = input(wire);
        if evidence["input_hash"].as_str() != Some(hash(&input)?.as_str()) {
            return Err(inconsistent());
        }
        for field in ["mean_interval_contract", "family_ref", "scope"] {
            input[field] = wire[field].clone();
        }
        if wire["input_hash"].as_str() != Some(hash(&input)?.as_str()) {
            return Err(inconsistent());
        }
    }
    let f2 = homogenization::recognize(evidence)?;
    let (classification, calculated, qualification, eligibility) =
        outcome(version, wire, calculate(evidence)?);
    if wire["engine_version"] != version.producer()
        || wire["classification"] != classification
        || wire["subject_property_id"].as_str() != Some(f2.subject_property_id.as_str())
        || wire["scientificQualification"] != qualification
        || wire["eligibility"] != eligibility
        || !exact_calculation(&wire["meanInterval"], &calculated)?
    {
        return Err(inconsistent());
    }
    let reasons = wire["eligibility"]["reasons"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect();
    Ok(ResultMeaning {
        subject_property_id: f2.subject_property_id,
        qualified: qualified(wire),
        reasons,
    })
}
fn exact_calculation(actual: &Value, expected: &Value) -> Result<bool, EngineError> {
    Ok(actual == expected && hash(actual)? == hash(expected)?)
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentEvidence<'a> {
    pub status: &'static str,
    pub subject_id: &'a str,
    pub mean_interval_contract: &'a Value,
    pub family_ref: &'a Value,
    pub scope: &'a Value,
    pub preparation: &'a Value,
    pub homogenization_evidence: &'a Value,
    pub mean_interval: &'a Value,
    pub scientific_qualification: &'a Value,
    pub eligibility: &'a Value,
}
pub(crate) fn document_evidence<'a>(
    wire: &'a Value,
    subject: &str,
) -> Result<DocumentEvidence<'a>, EngineError> {
    let id = wire["subject_property_id"]
        .as_str()
        .ok_or_else(|| invalid("F5 sem avaliando reconhecido."))?;
    if id != subject {
        return Err(invalid("Evidência documental F5 pertence a outro avaliando."));
    }
    let qualified = wire["scientificQualification"]["status"] == "qualified_in_scope";
    Ok(DocumentEvidence {
        status: if qualified { "qualified_in_scope" } else { "evidence_only_unqualified" },
        subject_id: id,
        mean_interval_contract: &wire["mean_interval_contract"],
        family_ref: &wire["family_ref"],
        scope: &wire["scope"],
        preparation: &wire["preparation"],
        homogenization_evidence: &wire["homogenizationEvidence"],
        mean_interval: &wire["meanInterval"],
        scientific_qualification: &wire["scientificQualification"],
        eligibility: &wire["eligibility"],
    })
}
