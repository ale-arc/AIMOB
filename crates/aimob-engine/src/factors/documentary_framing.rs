//! Read-only documentary item plan over a recognized IC80 candidate (F5, #707).
//!
//! The plan projects Tables 3 and 4 of the sealed profile named by the protocol. Professional
//! items stay pending, the effective total and grade stay empty, and the favorable ceiling is a
//! separate hypothesis with declared assumptions. Nothing here qualifies the procedure, sets a
//! precision grade or enables adoption.
use super::mean_interval::DocumentEvidence;
use super::source_contract::Contract;
use crate::{EngineError, canonical::canonical_hash, normative};
use serde_json::{Value, json};

fn protocol() -> Value {
    serde_json::from_str(include_str!(
        "../../../../protocols/urban-factor-documentary-framing/1.0.0.json"
    ))
    .expect("bundled factor framing protocol")
}

/// Identity of the documentary framing contract: protocol and schemas, canonically hashed.
pub fn contract() -> Contract {
    let schemas: Value = serde_json::from_str(include_str!(
        "../../../../protocols/urban-factor-documentary-framing/schemas-1.0.0.json"
    ))
    .expect("bundled factor framing schemas");
    Contract {
        version: "1.0.0".into(),
        sha256: canonical_hash(&json!({"protocol":protocol(),"schemas":schemas}))
            .expect("finite factor framing contract"),
    }
}

/// The profile the protocol names, resolved and verified against the official manifest.
pub(super) fn profile() -> Result<(Value, Value), EngineError> {
    let declared = protocol()["profile"].clone();
    let version = declared["profileVersion"].as_str().unwrap_or_default();
    let profile = normative::resolve(None, version).map_err(EngineError::Domain)?;
    let reference = json!({
        "profileId": profile["profileId"], "profileVersion": profile["profileVersion"],
        "profileHash": profile["profileHash"], "classification": profile["classification"],
        "label": profile["label"],
    });
    if reference != declared {
        return Err(EngineError::Domain(
            "Perfil documental de fatores diverge da identidade declarada no protocolo.".into(),
        ));
    }
    Ok((profile, reference))
}

fn rank(grade: &str) -> u64 {
    match grade {
        "III" => 3,
        "II" => 2,
        "I" => 1,
        _ => 0,
    }
}

fn item(
    id: &str,
    key: &str,
    state: &str,
    grade: Option<&str>,
    ceiling: Option<&str>,
    facts: Value,
    reason: &str,
) -> Value {
    json!({
        "id": id, "key": key,
        "evaluation": if ["2", "4"].contains(&id) { "automatic" } else { "professional" },
        "state": state, "candidateGrade": grade, "gradeCeiling": ceiling,
        "points": grade.map(rank), "facts": facts, "reasons": [reason],
    })
}

fn unavailable(what: &str) -> EngineError {
    EngineError::Domain(format!("Perfil documental sem {what}."))
}

/// Projects the plan of one subject from the IC80 evidence. `source` binds the plan to the
/// sealed execution it was read from; the caller verifies it before projecting.
pub fn project(evidence: &DocumentEvidence<'_>, source: Value) -> Result<Value, EngineError> {
    let (profile, profile_ref) = profile()?;
    let normative = &evidence.homogenization_evidence["normativeComponents"];
    if normative["profile"] != profile_ref {
        return Err(EngineError::Domain(
            "Componentes de fatores não correspondem ao perfil documental do protocolo.".into(),
        ));
    }
    let foundation = &profile["rules"]["factorTreatment"]["foundation"];
    let count = evidence.mean_interval["count"]
        .as_u64()
        .ok_or_else(|| EngineError::Domain("F5 sem contagem efetiva publicada.".into()))?;
    let limits = &foundation["table3"]["items"][1]["limits"];
    let mut data_grade = None;
    for grade in ["III", "II", "I"] {
        if count >= limits[grade].as_u64().ok_or_else(|| unavailable("limite de contagem"))? {
            data_grade = Some(grade);
            break;
        }
    }
    let adjustment = &normative["adjustmentIntervals"];
    let adjustment_grade = ["III", "II", "I"].into_iter().find(|grade| {
        adjustment[*grade]["state"] == "computed" && adjustment[*grade]["satisfied"] == true
    });
    let adjustment_state = if adjustment_grade.is_some() {
        "computed_limited"
    } else if ["III", "II", "I"].into_iter().all(|grade| adjustment[grade]["state"] == "computed") {
        "not_enquadrado"
    } else {
        "unavailable"
    };
    let reference_kind = &evidence.preparation["reference"]["kind"];
    let paradigm = reference_kind == "paradigm_situation";
    let items = json!([
        item(
            "1",
            "characterization",
            "pending",
            None,
            paradigm.then_some("I"),
            json!({"referenceKind": reference_kind}),
            "Caracterização exige evidência e revisão próprias; paradigma limita o item a I sem comprovar sua suficiência.",
        ),
        item(
            "2",
            "effective_data_count",
            if data_grade.is_some() { "computed_limited" } else { "not_enquadrado" },
            data_grade,
            None,
            json!({"count": count,
                "priceState": evidence.homogenization_evidence["homogenization"]["state"]}),
            "Contagem dos elementos efetivos congelados; quantidade não qualifica a amostra nem os preços indisponíveis.",
        ),
        item(
            "3",
            "market_data_identification",
            "pending",
            None,
            None,
            json!({"activeIds": evidence.mean_interval["activeIds"]}),
            "Identificação, características, fotos e observação local exigem evidência e revisão por comparável; nenhuma condição favorável é presumida.",
        ),
        item(
            "4",
            "adjustment_interval",
            adjustment_state,
            adjustment_grade,
            None,
            adjustment.clone(),
            "Intervalos de ajuste congelados da homogeneização, parcela aditiva sem oferta e exceção para n<5; alertas B.2.2 isolados continuam alertas, sem exclusão ou bloqueio automático.",
        ),
    ]);
    let additional = foundation["table4"]["grades"]["III"]["additionalRequirements"]["items"]
        .as_array()
        .ok_or_else(|| unavailable("requisitos adicionais do grau III"))?
        .iter()
        .map(|key| json!({"key": key, "state": "pending",
            "reason": "Exige fato profissional ou documental próprio; rascunho ou média candidata não satisfaz modalidade, identificação ou adoção elegível."}))
        .collect::<Vec<_>>();
    let hypothetical = hypothetical(foundation, data_grade, adjustment_grade, paradigm)?;
    Ok(json!({
        "contract": contract(), "classification": "limited_documentary_framing",
        "source": with_profile(source, &profile_ref, evidence),
        "table3": {"referenceId": foundation["table3"]["referenceId"], "items": items},
        "table4": {"referenceId": foundation["table4"]["referenceId"], "state": "pending",
            "totalPoints": null, "finalGrade": null, "gradeRules": foundation["table4"]["grades"],
            "gradeIIIRequirements": additional,
            "reason": "Itens profissionais 1 e 3 e requisitos adicionais continuam pendentes; total e grau efetivos não são preenchidos com hipótese favorável."},
        "hypothetical": hypothetical,
        "scientificQualification": evidence.scientific_qualification,
        "eligibility": {"foundation": false, "precision": false, "pointAdoption": false,
            "intervalAdoption": false, "reportConclusion": false,
            "reasons": ["Plano documental candidato não qualifica a família, as fontes ou a trajetória; nenhum teto hipotético habilita adoção ou conclusão."]},
    }))
}

fn with_profile(mut source: Value, profile: &Value, evidence: &DocumentEvidence<'_>) -> Value {
    source["subjectId"] = json!(evidence.subject_id);
    source["documentHash"] = evidence.scope["currentHead"]["documentHash"].clone();
    source["canonicalSampleHash"] = evidence.scope["currentHead"]["canonicalSampleHash"].clone();
    source["meanIntervalContract"] = evidence.mean_interval_contract.clone();
    source["familyRef"] = evidence.family_ref.clone();
    source["profile"] = profile.clone();
    source
}

/// Favorable ceiling under declared assumptions: Table 4 minimum points, mandatory items and
/// other-item minimums together, never the sum or the minimum of grades alone.
fn hypothetical(
    foundation: &Value,
    data: Option<&str>,
    adjustment: Option<&str>,
    paradigm: bool,
) -> Result<Value, EngineError> {
    let assumptions = json!([
        "Item 1 documentado até o teto declarado, sem presumir comprovação atual.",
        "Item 3 documentado em III, sem inventar foto, observação ou evidência.",
        "Requisitos adicionais de III satisfeitos apenas na hipótese, inclusive futura adoção elegível própria coincidente com a média candidata."
    ]);
    let Some((data, adjustment)) = data.zip(adjustment) else {
        return Ok(json!({"state": "hypothetical", "candidateGrade": null, "assumedPoints": null,
            "assumptions": assumptions,
            "reason": "Componente quantitativo indisponível ou não enquadrado impede o teto; pendência não recebe zero nem grau melhor."}));
    };
    let grades = [if paradigm { "I" } else { "III" }, data, "III", adjustment];
    let points: u64 = grades.iter().map(|grade| rank(grade)).sum();
    let mut ceiling = None;
    for grade in ["III", "II", "I"] {
        let rule = &foundation["table4"]["grades"][grade];
        let minimum = rule["minimumPoints"].as_u64().ok_or_else(|| unavailable("pontuação"))?;
        let mandatory =
            rule["mandatoryItems"].as_array().ok_or_else(|| unavailable("itens obrigatórios"))?;
        let mut satisfied = points >= minimum;
        for (index, value) in grades.iter().enumerate() {
            let id = (index + 1).to_string();
            let key = if mandatory.iter().any(|item| item == &id) {
                "mandatoryMinimumGrade"
            } else {
                "otherItemsMinimumGrade"
            };
            let floor = rule[key].as_str().ok_or_else(|| unavailable("grau mínimo"))?;
            satisfied &= rank(value) >= rank(floor);
        }
        if satisfied {
            ceiling = Some(grade);
            break;
        }
    }
    Ok(json!({"state": "hypothetical", "candidateGrade": ceiling, "assumedPoints": points,
        "assumptions": assumptions,
        "reason": "Somente teto sob condições documentais favoráveis explicitadas; não são pontos nem grau comprovados, e a qualificação continua ausente."}))
}
