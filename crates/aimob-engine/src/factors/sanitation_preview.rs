//! Explicit, immutable simulation of the versioned Chauvenet candidate.
use super::{
    homogenization, sanitation_preview_numerics as numerics,
    source_contract::{Contract, Preparation, ScientificQualification},
};
use crate::{EngineError, canonical::canonical_hash};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;

fn protocol() -> Value {
    serde_json::from_str(include_str!(
        "../../../../protocols/urban-factor-sanitation-preview/1.0.0.json"
    ))
    .expect("bundled preview protocol")
}
pub fn contract() -> Contract {
    let schemas: Value = serde_json::from_str(include_str!(
        "../../../../protocols/urban-factor-sanitation-preview/schemas-1.0.0.json"
    ))
    .expect("bundled preview schemas");
    Contract {
        version: "1.0.0".into(),
        sha256: canonical_hash(&json!({"protocol":protocol(),"schemas":schemas}))
            .expect("finite preview contract"),
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CriterionRef {
    pub criterion_id: String,
    pub criterion_version: String,
    pub criterion_hash: String,
}
pub fn criterion_ref() -> CriterionRef {
    CriterionRef {
        criterion_id: "chauvenet-candidate".into(),
        criterion_version: "1.0.0".into(),
        criterion_hash: canonical_hash(&protocol()["criterion"]).expect("finite criterion"),
    }
}
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub sources_contract: Contract,
    pub homogenization_contract: Contract,
    pub sanitation_preview_contract: Contract,
    pub criterion_ref: CriterionRef,
    pub preparation: Preparation,
    pub attribute_units: BTreeMap<String, String>,
    pub text_keys: Vec<String>,
}
fn homogenization_input(wire: &Value) -> Value {
    json!({"sources_contract":wire["sources_contract"],"homogenization_contract":wire["homogenization_contract"],"preparation":wire["preparation"],"attribute_units":wire["attribute_units"],"text_keys":wire["text_keys"]})
}
pub fn prepare(wire: &Value) -> Result<Request, EngineError> {
    validate_envelope_objects(wire)?;
    let request = Request::deserialize(wire)?;
    validate_selection(
        &request.sanitation_preview_contract,
        &request.criterion_ref,
        &request.homogenization_contract,
    )?;
    homogenization::prepare(&homogenization_input(wire))?;
    Ok(request)
}
fn validate_envelope_objects(wire: &Value) -> Result<(), EngineError> {
    if [
        "sources_contract",
        "homogenization_contract",
        "sanitation_preview_contract",
        "criterion_ref",
        "preparation",
    ]
    .iter()
    .any(|field| !wire[*field].is_object())
    {
        return Err(EngineError::Domain(
            "Contratos, critério e preparação da prévia exigem objetos JSON.".into(),
        ));
    }
    Ok(())
}
fn validate_selection(
    preview: &Contract,
    criterion: &CriterionRef,
    homogenization: &Contract,
) -> Result<(), EngineError> {
    if *preview != contract()
        || *criterion != criterion_ref()
        || *homogenization != homogenization::contract()
    {
        return Err(EngineError::Domain(
            "Contrato/critério explícito da prévia desconhecido ou homogeneização histórica."
                .into(),
        ));
    }
    Ok(())
}
#[derive(Clone, Debug)]
pub struct ResultMeaning {
    pub subject_property_id: String,
}
pub fn recognize(wire: &Value) -> Result<ResultMeaning, EngineError> {
    const FIELDS: [&str; 15] = [
        "sources_contract",
        "homogenization_contract",
        "sanitation_preview_contract",
        "criterion_ref",
        "preparation",
        "attribute_units",
        "text_keys",
        "engine_version",
        "input_hash",
        "subject_property_id",
        "classification",
        "homogenizationEvidence",
        "preview",
        "scientificQualification",
        "eligibility",
    ];
    let inconsistent =
        || EngineError::Domain("Prévia diverge da trajetória e identidade congeladas.".into());
    let object = wire.as_object().ok_or_else(inconsistent)?;
    if object.len() != FIELDS.len() || object.keys().any(|key| !FIELDS.contains(&key.as_str())) {
        return Err(inconsistent());
    }
    validate_envelope_objects(wire)?;
    validate_selection(
        &Contract::deserialize(&wire["sanitation_preview_contract"])?,
        &CriterionRef::deserialize(&wire["criterion_ref"])?,
        &Contract::deserialize(&wire["homogenization_contract"])?,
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
        let mut input = homogenization_input(wire);
        if evidence["input_hash"].as_str() != Some(hash(&input)?.as_str()) {
            return Err(inconsistent());
        }
        input["sanitation_preview_contract"] = wire["sanitation_preview_contract"].clone();
        input["criterion_ref"] = wire["criterion_ref"].clone();
        if wire["input_hash"].as_str() != Some(hash(&input)?.as_str()) {
            return Err(inconsistent());
        }
    }
    // The exact F2 recognizer drops its reconstruction before the preview is recomposed.
    let f2 = homogenization::recognize(evidence)?;
    if wire["engine_version"] != "3.0.0"
        || wire["classification"] != "sanitation_preview"
        || wire["subject_property_id"].as_str() != Some(f2.subject_property_id.as_str())
        || wire["scientificQualification"] != json!(ScientificQualification::not_established())
        || wire["eligibility"] != eligibility()
    {
        return Err(inconsistent());
    }
    let state = initial_state(
        wire,
        evidence,
        wire["preparation"]["canonicalSampleHash"].as_str().ok_or_else(inconsistent)?,
    );
    if simulate(state, evidence["homogenization"]["state"] == "computed")? != wire["preview"] {
        return Err(inconsistent());
    }
    Ok(ResultMeaning { subject_property_id: f2.subject_property_id })
}
fn eligibility() -> Value {
    json!({"preview":false,"acts":false,"precision":false,"adoption":false,"reasons":["Prévia somente leitura; sem qualificação do critério, atos, IC ou adoção."]})
}
fn initial_state(wire: &Value, evidence: &Value, canonical_sample_hash: &str) -> Value {
    json!({"sourcesContract":wire["sources_contract"],"homogenizationContract":wire["homogenization_contract"],"sanitationPreviewContract":wire["sanitation_preview_contract"],"criterionRef":wire["criterion_ref"],"canonicalSampleHash":canonical_sample_hash,"priceBasis":wire["preparation"]["priceBasis"],"reference":wire["preparation"]["reference"],"sourceVersions":wire["preparation"]["sourceVersions"],"attributeUnits":wire["attribute_units"],"textKeys":wire["text_keys"],"rows":evidence["homogenization"]["elements"]})
}
fn hash(state: &Value) -> Result<String, EngineError> {
    canonical_hash(state).map_err(EngineError::Canonicalization)
}
fn ids(rows: &[Value]) -> Vec<String> {
    rows.iter().map(|row| row["elementId"].as_str().expect("F2 row ID").into()).collect()
}
fn reason(state: &str) -> &'static str {
    match state {
        "criterion_met" => "O candidato atende ao critério estrito; isso não qualifica a amostra.",
        "operational_floor" => {
            "Piso operacional de três elementos; nenhum candidato examinado ou aprovação da amostra."
        }
        "insufficient" => "Amostra menor que três elementos; critério não examinável.",
        "degenerate" => "Preços constantes: desvio amostral zero; critério não examinável.",
        "input_unavailable" => "Homogeneização indisponível; prévia não examinável.",
        "operational_limit" => {
            "Limite de rodadas/entradas de IDs; nenhuma retirada adicional simulada."
        }
        _ => {
            "Componente numérico não representável ou fora do domínio n3–20000; sem aprovação da amostra."
        }
    }
}
fn simulate(mut state: Value, available: bool) -> Result<Value, EngineError> {
    let initial_state = state.clone();
    let initial_hash = hash(&state)?;
    let mut rounds = Vec::new();
    let mut entries = 0;
    let terminal;
    loop {
        if rounds.len() >= 64 {
            terminal = "operational_limit";
            break;
        }
        let rows = state["rows"].as_array().expect("state rows");
        let input_ids = ids(rows);
        let input_hash = hash(&state)?;
        let prices: Vec<_> = rows
            .iter()
            .map(|row| row["homogenizedValue"].as_f64().expect("F2 finite price"))
            .collect();
        let stats = numerics::statistics(&prices);
        let critical = numerics::critical_z(rows.len());
        let mut round = json!({"index":rounds.len()+1,"inputIds":input_ids,"inputStateHash":input_hash,"count":rows.len(),"mean":stats.mean,"sampleVariance":stats.variance,"sampleStandardDeviation":stats.deviation,"criticalZ":critical,"candidate":null,"z":null,"expectedCount":{"state":"not_examined","value":null,"reason":null},"decision":"not_examined","stopReason":null,"outputIds":input_ids,"outputStateHash":input_hash});
        let mut stop = if !available {
            Some("input_unavailable")
        } else if rows.len() < 3 {
            Some("insufficient")
        } else if rows.len() == 3 {
            Some("operational_floor")
        } else if critical.is_none() {
            Some("numerically_unavailable")
        } else if stats.deviation == Some(0.0) {
            Some("degenerate")
        } else if stats.deviation.is_none() {
            Some("numerically_unavailable")
        } else {
            None
        };
        let mut removal = None;
        if stop.is_none() {
            let mean = stats.mean.expect("representable mean");
            let deviation = stats.deviation.expect("representable deviation");
            let mut selected = 0;
            let mut distance = (prices[0] - mean).abs();
            for (position, price) in prices.iter().enumerate().skip(1) {
                let next = (*price - mean).abs();
                if next > distance {
                    selected = position;
                    distance = next;
                }
            }
            let z = distance / deviation;
            let canonical_position = initial_state["rows"]
                .as_array()
                .expect("frozen rows")
                .iter()
                .position(|row| row["elementId"] == input_ids[selected])
                .expect("candidate in frozen order");
            round["candidate"] = json!({"elementId":input_ids[selected],"canonicalPosition":canonical_position,"value":prices[selected],"distance":distance});
            round["z"] = json!(z);
            let count = numerics::survival(z)
                .map(|tail| 2.0 * rows.len() as f64 * tail)
                .filter(|value| value.is_normal());
            if let Some(count) = count {
                round["expectedCount"] = json!({"state":"computed","value":count,"reason":null});
                if z > critical.expect("representable threshold") {
                    round["decision"] = json!("remove_simulated");
                    removal = Some(selected);
                } else {
                    round["decision"] = json!("retain");
                    stop = Some("criterion_met");
                }
            } else {
                round["expectedCount"] = json!({"state":"unavailable","value":null,"reason":"Cauda normal em underflow/subnormal ou contagem esperada não representável; sem zero fabricado."});
                stop = Some("numerically_unavailable");
            }
        }
        let cost = 2 * input_ids.len() - usize::from(removal.is_some());
        if entries + cost > 100000 {
            terminal = "operational_limit";
            break;
        }
        entries += cost;
        if let Some(selected) = removal {
            state["rows"].as_array_mut().expect("state rows").remove(selected);
        }
        round["stopReason"] = json!(stop);
        round["outputIds"] = json!(ids(state["rows"].as_array().expect("state rows")));
        round["outputStateHash"] = json!(hash(&state)?);
        rounds.push(round);
        if let Some(stop) = stop {
            terminal = stop;
            break;
        }
    }
    let final_ids = ids(state["rows"].as_array().expect("state rows"));
    let final_hash = hash(&state)?;
    drop(state);
    let mut preview = json!({"state":terminal,"reasons":[reason(terminal)],"initialStateHash":initial_hash,"finalStateHash":final_hash});
    let fields = preview.as_object_mut().expect("preview object");
    fields.insert("initialState".into(), initial_state);
    fields.insert("rounds".into(), Value::Array(rounds));
    fields.insert("finalIds".into(), final_ids.into());
    Ok(preview)
}
pub(crate) fn execute(request: Request, wire: Value) -> Result<Value, EngineError> {
    let subject_property_id = request.preparation.subject_id.clone();
    let canonical_sample_hash = request.preparation.canonical_sample_hash.clone();
    drop(request);
    let input_hash = hash(&wire)?;
    let evidence = {
        let f2_input = homogenization_input(&wire);
        let f2_request = homogenization::prepare(&f2_input)?;
        homogenization::execute(&f2_request, f2_input)?
    };
    let initial_state = initial_state(&wire, &evidence, &canonical_sample_hash);
    let preview = simulate(initial_state, evidence["homogenization"]["state"] == "computed")?;
    let mut result = wire;
    let fields = result.as_object_mut().expect("validated command object");
    fields.insert("engine_version".into(), json!("3.0.0"));
    fields.insert("input_hash".into(), json!(input_hash));
    fields.insert("subject_property_id".into(), json!(subject_property_id));
    fields.insert("classification".into(), json!("sanitation_preview"));
    fields.insert("homogenizationEvidence".into(), evidence);
    fields.insert("preview".into(), preview);
    fields.insert(
        "scientificQualification".into(),
        json!(ScientificQualification::not_established()),
    );
    fields.insert("eligibility".into(), eligibility());
    Ok(result)
}
