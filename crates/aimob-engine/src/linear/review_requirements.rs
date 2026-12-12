//! Frozen, method-specific review requirements. A professional act cannot qualify a family.
use crate::canonical::canonical_hash;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Contract {
    pub version: String,
    pub sha256: String,
}
fn sealed(version: &str, text: &str) -> Contract {
    Contract {
        version: version.into(),
        sha256: canonical_hash(&serde_json::from_str::<Value>(text).expect("review protocol"))
            .expect("canonical review protocol"),
    }
}
/// Current contract: the autocorrelation family admits the statistical procedure over the
/// qualified Breusch-Godfrey LM(1), and only when the result carries it.
pub fn contract() -> Contract {
    sealed("1.1.0", include_str!("../../../../protocols/urban-inference-review/1.1.0.json"))
}
/// Contract of results sealed before that; they are recognized and replayed as they were, with
/// graphical and manual procedures only.
pub fn historical_contract() -> Contract {
    sealed("1.0.0", include_str!("../../../../protocols/urban-inference-review/1.0.0.json"))
}
pub fn validate(
    reference: Option<&Contract>,
    inference: bool,
    diagnostics: bool,
) -> Result<(), String> {
    if let Some(reference) = reference {
        if *reference != contract() && *reference != historical_contract() {
            return Err("Contrato de revisão com versão ou hash divergente.".into());
        }
        if !inference || !diagnostics {
            return Err("Revisão tipada exige os contratos de inferência e diagnósticos.".into());
        }
    }
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Relevance {
    NormativeRequirement,
    RelevantSignal,
    OptionalComplement,
}
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Procedure {
    Graphical,
    Manual,
    Statistical,
}
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ExecutionStatus {
    Completed,
    Unavailable,
}
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum InferentialStatus {
    Qualified,
    Unqualified,
    Descriptive,
    NotApplicable,
}
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum QualificationStatus {
    Qualified,
    NotEstablished,
}
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SignalKey {
    Koenker,
    White,
    KoenkerWhiteDiscordance,
    DurbinWatsonScreening,
    BreuschGodfreyCandidate,
    BreuschGodfreyLm1,
}
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SignalClassification {
    ConditionalHypothesis,
    ConditionalComparison,
    DescriptiveScreening,
    CandidateMathematical,
}
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SignalStatus {
    Rejected,
    NotRejected,
    Alert,
    NoAlert,
    Unavailable,
    Discordance,
    Agreement,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Signal {
    pub key: SignalKey,
    pub classification: SignalClassification,
    pub status: SignalStatus,
    pub reason: String,
    pub evidence_refs: Vec<EvidenceReference>,
}
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EvidenceReference {
    pub id: String,
    pub path: String,
    pub sha256: String,
    pub method: String,
    pub variant: Option<String>,
    pub execution_status: ExecutionStatus,
    pub inferential_status: InferentialStatus,
    pub qualification_status: QualificationStatus,
    pub allowed_procedures: Vec<Procedure>,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FamilyRequirement {
    pub key: String,
    pub label: String,
    pub relevance: Relevance,
    pub required: bool,
    pub reason: String,
    pub reference_ids: Vec<String>,
    pub allowed_procedures: Vec<Procedure>,
    pub evidence_refs: Vec<EvidenceReference>,
    pub signals: Vec<Signal>,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Requirements {
    pub contract: Contract,
    pub requirements_hash: String,
    pub profile: Value,
    pub policy: Value,
    pub allowed_reference_ids: Vec<String>,
    pub families: Vec<FamilyRequirement>,
}

const EXAMINATION: [Procedure; 2] = [Procedure::Graphical, Procedure::Manual];
/// Identity of the Breusch-Godfrey LM(1) as the evidence of a statistical answer.
pub const BREUSCH_GODFREY_EVIDENCE: &str = "autocorrelation:breusch_godfrey_lm_1";
const BREUSCH_GODFREY: &str = "/diagnostics/autocorrelation/details/tests/breusch_godfrey";

/// Evidence of the executed test a family may be answered with, beside its frozen output. Only
/// the Breusch-Godfrey LM(1) has one: qualified by the reference campaign and executed in an
/// admitted serial scope, under the contract that admits it.
fn statistical_evidence(
    wire: &Value,
    key: &str,
    reference: &Contract,
) -> Result<Option<EvidenceReference>, String> {
    if key != "autocorrelation" || *reference != contract() {
        return Ok(None);
    }
    let source = wire.pointer(BREUSCH_GODFREY).ok_or("BG candidato ausente.")?;
    if breusch_godfrey_status(source) != InferentialStatus::Qualified {
        return Ok(None);
    }
    Ok(Some(EvidenceReference {
        allowed_procedures: vec![Procedure::Statistical],
        ..signal_reference(
            wire,
            BREUSCH_GODFREY,
            BREUSCH_GODFREY_EVIDENCE,
            InferentialStatus::Qualified,
        )?
    }))
}
fn breusch_godfrey_status(source: &Value) -> InferentialStatus {
    if source["qualification"] == "established_by_reference_campaign"
        && source["execution_status"] == "completed"
    {
        InferentialStatus::Qualified
    } else {
        InferentialStatus::Unqualified
    }
}
fn family_procedures(statistical: Option<&EvidenceReference>) -> Vec<Procedure> {
    let mut procedures = EXAMINATION.to_vec();
    procedures.extend(statistical.map(|_| Procedure::Statistical));
    procedures
}

/// Freeze existing output identities; this resolver neither recomputes tests nor qualifies them.
pub fn build(result: &super::RegressionResult, profile: &Value) -> Result<Requirements, String> {
    let contract = result.review_contract.clone().ok_or("Resultado sem contrato de revisão.")?;
    let wire = serde_json::to_value(result).map_err(|e| e.to_string())?;
    let allowed_reference_ids: Vec<String> = profile["references"]
        .as_array()
        .ok_or("Perfil sem referências.")?
        .iter()
        .filter_map(|reference| reference["id"].as_str().map(str::to_owned))
        .collect();
    let mut families = Vec::new();
    for (key, label) in [
        ("normality", "Normalidade"),
        ("homoscedasticity", "Homocedasticidade"),
        ("influence", "Influência"),
        ("autocorrelation", "Autocorrelação"),
        ("multicollinearity", "Multicolinearidade"),
        ("outliers", "Pontos atípicos"),
        ("robust_comparison", "Comparação clássica e robusta"),
    ] {
        let robust = key == "robust_comparison";
        let path = if robust {
            "/compliance/robust_comparison".to_string()
        } else {
            format!("/diagnostics/{key}")
        };
        let source = wire.pointer(&path).ok_or("Resultado sem evidência da família de revisão.")?;
        let required = !robust || source["status"] != "agreement";
        let reason = if robust && required {
            "Comparação clássica e robusta divergente ou inconclusiva exige resolução profissional pertinente."
        } else if robust {
            "Comparação concordante é complemento; não cria obrigação universal adicional."
        } else {
            "Exame profissional dos pressupostos pertinentes preserva a obrigação normativa; indisponibilidade de um teste complementar não a substitui."
        };
        let statistical = statistical_evidence(&wire, key, &contract)?;
        let execution_status = if source["execution_status"] == "completed" || robust {
            ExecutionStatus::Completed
        } else {
            ExecutionStatus::Unavailable
        };
        let evidence = EvidenceReference {
            id: format!("{key}:frozen_output"),
            path,
            sha256: canonical_hash(source).map_err(|e| e.to_string())?,
            method: if robust { "classical_robust_comparison" } else { key }.into(),
            variant: source["variant"].as_str().map(str::to_owned),
            execution_status,
            inferential_status: if ["normality", "homoscedasticity", "autocorrelation"]
                .contains(&key)
            {
                InferentialStatus::Unqualified
            } else {
                InferentialStatus::Descriptive
            },
            qualification_status: QualificationStatus::NotEstablished,
            allowed_procedures: EXAMINATION.to_vec(),
        };
        let reference_ids = [if key == "autocorrelation" { "NBR2-A.2.1.4" } else { "NBR2-A.2" }]
            .into_iter()
            .filter(|id| allowed_reference_ids.iter().any(|reference| reference == id))
            .map(str::to_owned)
            .collect();
        let signals = signals(&wire, key)?;
        let reason = if signals.is_empty() {
            reason.to_string()
        } else {
            format!(
                "{reason} Sinais congelados: {}",
                signals.iter().map(|signal| signal.reason.as_str()).collect::<Vec<_>>().join(" ")
            )
        };
        families.push(FamilyRequirement {
            key: key.into(),
            label: label.into(),
            relevance: if !robust {
                Relevance::NormativeRequirement
            } else if required {
                Relevance::RelevantSignal
            } else {
                Relevance::OptionalComplement
            },
            required,
            reason,
            reference_ids,
            allowed_procedures: family_procedures(statistical.as_ref()),
            evidence_refs: std::iter::once(evidence).chain(statistical).collect(),
            signals,
        });
    }
    let mut requirements = Requirements {
        contract,
        requirements_hash: String::new(),
        profile: super::framing::reference(profile),
        policy: result.policy.clone(),
        allowed_reference_ids,
        families,
    };
    let mut unsigned = serde_json::to_value(&requirements).map_err(|e| e.to_string())?;
    unsigned.as_object_mut().expect("requirements object").remove("requirementsHash");
    requirements.requirements_hash = canonical_hash(&unsigned).map_err(|e| e.to_string())?;
    Ok(requirements)
}

/// Whether the result was produced under the current review regime.
pub fn applies(wire: &Value) -> bool {
    wire.get("review_contract").is_some()
}

pub fn verify_wire(wire: &Value) -> Result<(), String> {
    let present = applies(wire);
    if wire["engine_version"] == super::regression::REVIEW_PRODUCER && !present {
        return Err("Produtor 2.11 exige regime de revisão congelado.".into());
    }
    if !present {
        if wire.get("review_requirements").is_some() {
            return Err("Requisitos de revisão sem contrato próprio.".into());
        }
        return Ok(());
    }
    let reference: Contract =
        serde_json::from_value(wire["review_contract"].clone()).map_err(|e| e.to_string())?;
    validate(
        Some(&reference),
        wire.get("inference_contract").is_some(),
        wire.get("diagnostics_contract").is_some(),
    )?;
    let requirements: Requirements =
        serde_json::from_value(wire["review_requirements"].clone()).map_err(|e| e.to_string())?;
    let mut unsigned = serde_json::to_value(&requirements).map_err(|e| e.to_string())?;
    unsigned.as_object_mut().expect("requirements object").remove("requirementsHash");
    if requirements.contract != reference
        || canonical_hash(&unsigned).map_err(|e| e.to_string())? != requirements.requirements_hash
        || requirements.profile != wire["compliance"]["profile"]
        || requirements.policy != wire["policy"]
    {
        return Err("Identidade dos requisitos de revisão divergente.".into());
    }
    let keys = [
        "normality",
        "homoscedasticity",
        "influence",
        "autocorrelation",
        "multicollinearity",
        "outliers",
        "robust_comparison",
    ];
    if requirements.families.len() != keys.len() {
        return Err("Famílias de revisão incompletas.".into());
    }
    for (family, key) in requirements.families.iter().zip(keys) {
        let robust = key == "robust_comparison";
        let required = !robust || wire["compliance"]["robust_comparison"]["status"] != "agreement";
        let relevance = if !robust {
            Relevance::NormativeRequirement
        } else if required {
            Relevance::RelevantSignal
        } else {
            Relevance::OptionalComplement
        };
        let statistical = statistical_evidence(wire, key, &reference)?;
        let Some((evidence, others)) = family.evidence_refs.split_first() else {
            return Err("Família de revisão sem evidência congelada.".into());
        };
        if family.key != key
            || family.required != required
            || family.relevance != relevance
            || family.allowed_procedures != family_procedures(statistical.as_ref())
            || others != statistical.as_slice()
        {
            return Err("Relevância ou procedimento de revisão divergente.".into());
        }
        if serde_json::to_value(&family.signals).map_err(|e| e.to_string())?
            != serde_json::to_value(signals(wire, key)?).map_err(|e| e.to_string())?
        {
            return Err("Sinais de revisão divergentes das fontes congeladas.".into());
        }
        let expected_path = if robust {
            "/compliance/robust_comparison".to_string()
        } else {
            format!("/diagnostics/{key}")
        };
        let source = wire.pointer(&expected_path).ok_or("Fonte de revisão ausente.")?;
        if evidence.path != expected_path
            || evidence.id != format!("{key}:frozen_output")
            || evidence.sha256 != canonical_hash(source).map_err(|e| e.to_string())?
            || evidence.qualification_status != QualificationStatus::NotEstablished
            || evidence.allowed_procedures != EXAMINATION
        {
            return Err("Evidência ou qualificação da revisão divergente.".into());
        }
    }
    Ok(())
}

fn signal_reference(
    wire: &Value,
    path: &str,
    id: &str,
    inferential_status: InferentialStatus,
) -> Result<EvidenceReference, String> {
    let source = wire.pointer(path).ok_or("Fonte de sinal ausente.")?;
    Ok(EvidenceReference {
        id: id.into(),
        path: path.into(),
        sha256: canonical_hash(source).map_err(|e| e.to_string())?,
        method: source["method"].as_str().unwrap_or(id).into(),
        variant: source["variant"].as_str().map(str::to_owned),
        execution_status: if source["execution_status"] == "completed" {
            ExecutionStatus::Completed
        } else {
            ExecutionStatus::Unavailable
        },
        qualification_status: if inferential_status == InferentialStatus::Qualified {
            QualificationStatus::Qualified
        } else {
            QualificationStatus::NotEstablished
        },
        inferential_status,
        allowed_procedures: EXAMINATION.to_vec(),
    })
}
fn conditional_status(source: &Value) -> SignalStatus {
    match source["conditional_hypothesis_result"].as_str() {
        Some("rejected") => SignalStatus::Rejected,
        Some("not_rejected") => SignalStatus::NotRejected,
        _ => SignalStatus::Unavailable,
    }
}
fn signals(wire: &Value, key: &str) -> Result<Vec<Signal>, String> {
    let mut signals = Vec::new();
    if key == "homoscedasticity" {
        for (name, label, signal_key) in
            [("breusch_pagan", "Koenker", SignalKey::Koenker), ("white", "White", SignalKey::White)]
        {
            let path = format!("/diagnostics/homoscedasticity/details/tests/{name}");
            let source = wire.pointer(&path).ok_or("Teste complementar ausente.")?;
            let status = conditional_status(source);
            let reason = match status {
                SignalStatus::Rejected => format!(
                    "{label}: hipótese condicional rejeitada; revisar pressupostos e efeitos, sem declarar ato profissional rejeitado."
                ),
                SignalStatus::NotRejected => format!(
                    "{label}: hipótese condicional não rejeitada; isso não comprova homocedasticidade nem qualifica inferência."
                ),
                _ => format!(
                    "{label}: complemento indisponível ({}) ; ausência não cria obrigação universal adicional.",
                    source["unavailable_reason"].as_str().unwrap_or("cálculo indisponível")
                ),
            };
            signals.push(Signal {
                key: signal_key,
                classification: SignalClassification::ConditionalHypothesis,
                status,
                reason,
                evidence_refs: vec![signal_reference(
                    wire,
                    &path,
                    label,
                    InferentialStatus::Unqualified,
                )?],
            });
        }
        let (a, b) = (&signals[0].status, &signals[1].status);
        let status = if *a == SignalStatus::Unavailable || *b == SignalStatus::Unavailable {
            SignalStatus::Unavailable
        } else if a != b {
            SignalStatus::Discordance
        } else {
            SignalStatus::Agreement
        };
        let reason = match status {
            SignalStatus::Discordance => {
                "Koenker/White: discordância entre hipóteses condicionais exige explicar efeitos e pressupostos pertinentes."
            }
            SignalStatus::Agreement => {
                "Koenker/White: leituras condicionais concordantes, sem comprovação ou qualificação dos pressupostos."
            }
            _ => {
                "Koenker/White: comparação indisponível por ausência de um complemento; não equivale a concordância."
            }
        };
        signals.push(Signal {
            key: SignalKey::KoenkerWhiteDiscordance,
            classification: SignalClassification::ConditionalComparison,
            status,
            reason: reason.into(),
            evidence_refs: signals.iter().flat_map(|signal| signal.evidence_refs.clone()).collect(),
        });
    } else if key == "autocorrelation" {
        let dw_path = "/diagnostics/autocorrelation/details/tests/durbin_watson";
        let source = wire.pointer(dw_path).ok_or("DW descritivo ausente.")?;
        let status = match source["screening_status"].as_str() {
            Some("alert") => SignalStatus::Alert,
            Some("no_alert") => SignalStatus::NoAlert,
            _ => SignalStatus::Unavailable,
        };
        signals.push(Signal {key:SignalKey::DurbinWatsonScreening,classification:SignalClassification::DescriptiveScreening,status,
            reason:format!("DW: triagem descritiva {} ; valor-p bilateral qualificado indisponível. Ordenação e sinais gráficos permanecem pertinentes.",source["screening_status"].as_str().unwrap_or("indisponível")),
            evidence_refs:vec![signal_reference(wire,dw_path,"durbin_watson_screening",InferentialStatus::Descriptive)?]});
        let source = wire.pointer(BREUSCH_GODFREY).ok_or("BG candidato ausente.")?;
        // Results sealed before the qualification keep the candidate signal they had.
        if source["qualification"] == "established_by_reference_campaign" {
            let status = conditional_status(source);
            let reason = match status {
                SignalStatus::Rejected => "BG LM(1): teste qualificado rejeita a ausência de autocorrelação de primeira ordem ao alpha serial da política; revisar especificação e pressupostos.".to_string(),
                SignalStatus::NotRejected => "BG LM(1): teste qualificado não rejeita a ausência de autocorrelação de primeira ordem; não rejeição não comprova independência.".to_string(),
                _ => format!("BG LM(1): teste qualificado indisponível ({}); a evidência gráfica e o exame profissional permanecem.", source["unavailable_reason"].as_str().unwrap_or("indisponível")),
            };
            signals.push(Signal {
                key: SignalKey::BreuschGodfreyLm1,
                classification: SignalClassification::ConditionalHypothesis,
                status,
                reason,
                evidence_refs: vec![signal_reference(
                    wire,
                    BREUSCH_GODFREY,
                    "breusch_godfrey_lm_1",
                    breusch_godfrey_status(source),
                )?],
            });
        } else {
            signals.push(Signal {key:SignalKey::BreuschGodfreyCandidate,classification:SignalClassification::CandidateMathematical,status:conditional_status(source),
                reason:format!("BG: candidato matemático {} ; escopo admitido ou declaração textual não estabelecem qualificação inferencial.",source["conditional_hypothesis_result"].as_str().unwrap_or(source["unavailable_reason"].as_str().unwrap_or("indisponível"))),
                evidence_refs:vec![signal_reference(wire,BREUSCH_GODFREY,"breusch_godfrey_candidate",InferentialStatus::Unqualified)?]});
        }
    }
    Ok(signals)
}
