//! Own IC80 mathematical evidence; qualification and adoption are not established.
use super::{
    homogenization, mean_interval_numerics as numerics,
    source_contract::{Contract, Preparation, ScientificQualification},
};
use crate::{EngineError, canonical::canonical_hash};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

fn protocol() -> Value {
    serde_json::from_str(include_str!(
        "../../../../protocols/urban-factor-mean-interval/1.0.0.json"
    ))
    .expect("bundled mean interval protocol")
}
pub fn contract() -> Contract {
    let schemas: Value = serde_json::from_str(include_str!(
        "../../../../protocols/urban-factor-mean-interval/schemas-1.0.0.json"
    ))
    .expect("bundled mean interval schemas");
    Contract {
        version: "1.0.0".into(),
        sha256: canonical_hash(&json!({"protocol":protocol(),"schemas":schemas}))
            .expect("finite mean interval contract"),
    }
}
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FamilyRef {
    pub family_id: String,
    pub family_version: String,
    pub family_hash: String,
}
pub fn family_ref() -> FamilyRef {
    FamilyRef {
        family_id: "student-mean-ic80-candidate".into(),
        family_version: "1.0.0".into(),
        family_hash: canonical_hash(&protocol()["family"]).expect("finite family"),
    }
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
pub fn validate_selection(
    selected: &Contract,
    family: &FamilyRef,
    f2: &Contract,
) -> Result<(), EngineError> {
    if *selected != contract() || *family != family_ref() || *f2 != homogenization::contract() {
        return Err(invalid("Contrato/família F5 desconhecidos ou homogeneização histórica."));
    }
    Ok(())
}
fn validate_scope(scope: &Scope, sample_hash: &str) -> Result<(), EngineError> {
    let head = &scope.current_head;
    if !uuid(&head.appraisal_id)
        || head.revision < 1
        || !digest(&head.document_hash)
        || head.canonical_sample_hash != sample_hash
        || scope.factor_treatment != "not_established"
    {
        return Err(invalid(
            "Scope F5 diverge do head/amostra ou afirma tratamento qualificado inexistente.",
        ));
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
    validate_selection(
        &request.mean_interval_contract,
        &request.family_ref,
        &request.homogenization_contract,
    )?;
    validate_scope(&request.scope, &request.preparation.canonical_sample_hash)?;
    homogenization::prepare(&input(wire))?;
    Ok(request)
}
fn eligibility() -> Value {
    json!({"precision":false,"pointAdoption":false,"intervalAdoption":false,"reportConclusion":false,"reasons":["IC80 candidato sem qualificação efetiva do procedimento/fatores/fontes e trajetória; adoção pontual e intervalar bloqueadas.","Refs vazias não comprovam ausência de seleção; declaração/credencial/assinatura não conferem cobertura."]})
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
pub fn execute(request: Request, mut wire: Value) -> Result<Value, EngineError> {
    let input_hash = hash(&wire)?;
    let subject = request.preparation.subject_id.clone();
    drop(request);
    let mut f2_wire = input(&wire);
    let f2_request = homogenization::prepare(&f2_wire)?;
    f2_wire = homogenization::execute(&f2_request, f2_wire)?;
    drop(f2_request);
    let calculated = calculate(&f2_wire)?;
    let fields = wire.as_object_mut().expect("validated F5 object");
    fields.insert("engine_version".into(), json!("4.0.0"));
    fields.insert("input_hash".into(), json!(input_hash));
    fields.insert("subject_property_id".into(), json!(subject));
    fields.insert("classification".into(), json!("limited_mean_interval"));
    fields.insert("homogenizationEvidence".into(), f2_wire);
    fields.insert("meanInterval".into(), calculated);
    fields.insert(
        "scientificQualification".into(),
        json!(ScientificQualification::not_established()),
    );
    fields.insert("eligibility".into(), eligibility());
    Ok(wire)
}
#[derive(Clone, Debug)]
pub struct ResultMeaning {
    pub subject_property_id: String,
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
    validate_selection(&selected, &family, &f2)?;
    validate_scope(
        &scope,
        wire["preparation"]["canonicalSampleHash"].as_str().ok_or_else(inconsistent)?,
    )?;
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
    if wire["engine_version"] != "4.0.0"
        || wire["classification"] != "limited_mean_interval"
        || wire["subject_property_id"].as_str() != Some(f2.subject_property_id.as_str())
        || wire["scientificQualification"] != json!(ScientificQualification::not_established())
        || wire["eligibility"] != eligibility()
        || !exact_calculation(&wire["meanInterval"], &calculate(evidence)?)?
    {
        return Err(inconsistent());
    }
    Ok(ResultMeaning { subject_property_id: f2.subject_property_id })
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
    Ok(DocumentEvidence {
        status: "evidence_only_unqualified",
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
