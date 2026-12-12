//! Current review regime (`urban-inference-review`): the professional act answers the
//! requirements frozen in the result, by relevance. A negative or incomplete act is sealed as
//! such, without a positive grade, and never qualifies a statistical family.

use crate::{CoreError, Result};
use aimob_engine::linear::{
    framing,
    review_requirements::{
        self, Contract, FamilyRequirement, InferentialStatus, Procedure, QualificationStatus,
        Requirements, SignalKey,
    },
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// Identity of the frozen requirements the appraiser reviewed.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RequirementsRef {
    pub contract: Contract,
    pub requirements_hash: String,
}

/// Identity of the frozen evidence one diagnostic review answers.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EvidenceRef {
    pub id: String,
    pub sha256: String,
}

/// One diagnostic review as the regime reads it.
pub struct Answer<'a> {
    pub key: &'a str,
    pub procedure: &'a str,
    pub conclusion: &'a str,
    pub evidence_ref: Option<&'a EvidenceRef>,
}

/// What the regime concluded about the act; sealed with it.
pub struct Outcome {
    pub requirements: Value,
    pub evidence_refs: Vec<EvidenceRef>,
    pub rejected: bool,
    pub blocking_reasons: Vec<String>,
}

impl Outcome {
    pub fn positive(&self) -> bool {
        !self.rejected && self.blocking_reasons.is_empty()
    }
    pub fn status(&self) -> &'static str {
        if self.rejected {
            "rejected"
        } else if self.positive() {
            "accepted"
        } else {
            "pending"
        }
    }
    pub fn to_json(&self) -> Value {
        json!({"status": self.status(), "blockingReasons": self.blocking_reasons})
    }
}

/// Whether the result was produced under the current review regime.
pub fn applies(result: &Value) -> bool {
    result.get("review_contract").is_some()
}

fn frozen(result: &Value, profile: &Value) -> Result<Requirements> {
    review_requirements::verify_wire(result).map_err(CoreError::invalid)?;
    let requirements: Requirements = serde_json::from_value(result["review_requirements"].clone())?;
    if requirements.profile != framing::reference(profile) {
        return Err(CoreError::conflict("Requisitos de revisão de outro perfil."));
    }
    Ok(requirements)
}

/// The frozen evidence the answer names or, when it names none, the one its procedure examines.
fn evidence_for<'a>(
    family: &'a FamilyRequirement,
    reference: Option<&EvidenceRef>,
    procedure: &Procedure,
) -> Result<&'a review_requirements::EvidenceReference> {
    let evidence = &family.evidence_refs;
    match reference {
        Some(r) => {
            evidence.iter().find(|e| r.id == e.id && r.sha256 == e.sha256).ok_or_else(|| {
                CoreError::conflict(format!(
                    "{}: a referência {} não pertence à evidência desta família.",
                    family.label, r.id
                ))
            })
        }
        None => evidence
            .iter()
            .find(|e| e.allowed_procedures.contains(procedure))
            .or(evidence.first())
            .ok_or_else(|| {
                CoreError::invalid(format!("{}: família sem evidência congelada.", family.label))
            }),
    }
}

/// Names the family and why the procedure does not stand on the evidence of the answer.
fn refused_procedure(
    family: &FamilyRequirement,
    evidence: &review_requirements::EvidenceReference,
    contract: &Contract,
    procedure: &Procedure,
) -> CoreError {
    let serial = family.signals.iter().find(|signal| {
        matches!(signal.key, SignalKey::BreuschGodfreyLm1 | SignalKey::BreuschGodfreyCandidate)
    });
    let reason = if family.allowed_procedures.contains(procedure) {
        format!("a evidência citada ({}) não é a que esse procedimento examina.", evidence.id)
    } else {
        match serial {
            Some(signal) if signal.evidence_refs.iter().all(qualified) => {
                "esse protocolo não admite o BG LM(1) qualificado como procedimento; execute novamente a regressão.".into()
            }
            Some(signal) => signal.reason.clone(),
            None => "a família não tem teste qualificado.".into(),
        }
    };
    CoreError::invalid(format!(
        "{}: procedimento não autorizado pela evidência e qualificação congeladas sob o protocolo de revisão {}: {reason}",
        family.label, contract.version
    ))
}

fn qualified(evidence: &review_requirements::EvidenceReference) -> bool {
    evidence.qualification_status == QualificationStatus::Qualified
        && evidence.inferential_status == InferentialStatus::Qualified
}

/// Reads the act against the frozen requirements. Formal errors refuse; unresolved obligations
/// become blocking reasons of a sealed, non-positive act.
pub fn assess(
    result: &Value,
    profile: &Value,
    reference: Option<&RequirementsRef>,
    answers: &[Answer<'_>],
    final_grade_declared: bool,
) -> Result<Outcome> {
    let requirements = frozen(result, profile)?;
    if reference.is_some_and(|r| {
        r.contract != requirements.contract || r.requirements_hash != requirements.requirements_hash
    }) {
        return Err(CoreError::conflict("Requisitos de revisão divergentes da execução."));
    }
    let rejected = answers.iter().any(|answer| answer.conclusion == "rejected");
    if rejected && final_grade_declared {
        return Err(CoreError::invalid("Ato rejeitado deve registrar ausência de grau final."));
    }
    let mut blocking_reasons = Vec::new();
    let mut evidence_refs = Vec::new();
    for answer in answers {
        let family = requirements
            .families
            .iter()
            .find(|family| family.key == answer.key)
            .ok_or_else(|| CoreError::invalid("Família ausente dos requisitos congelados."))?;
        let procedure: Procedure = serde_json::from_value(json!(answer.procedure))
            .map_err(|_| CoreError::invalid("Procedimento de revisão inválido."))?;
        let evidence = evidence_for(family, answer.evidence_ref, &procedure)?;
        if !family.allowed_procedures.contains(&procedure)
            || !evidence.allowed_procedures.contains(&procedure)
            || (procedure == Procedure::Statistical && !qualified(evidence))
        {
            return Err(refused_procedure(family, evidence, &requirements.contract, &procedure));
        }
        if answer.conclusion == "rejected" {
            blocking_reasons.push(format!("{}: ato profissional rejeitado", family.label));
        } else if family.required && answer.conclusion == "not_applicable" {
            blocking_reasons.push(format!(
                "{}: obrigação normativa ou sinal pertinente não resolvido",
                family.label
            ));
        }
        evidence_refs
            .push(EvidenceRef { id: evidence.id.clone(), sha256: evidence.sha256.clone() });
    }
    for family in requirements.families.iter().filter(|family| family.required) {
        if !answers.iter().any(|answer| answer.key == family.key) {
            blocking_reasons.push(format!("{}: revisão obrigatória pendente", family.label));
        }
    }
    // An analysis registered without a grade stays legitimate offline (custom profile,
    // micronumerosity, consigned arbitration insufficiency); only unresolved reviews block.
    Ok(Outcome {
        requirements: result["review_requirements"].clone(),
        evidence_refs,
        rejected,
        blocking_reasons,
    })
}

/// A current regression decision opens only over an accepted act of the same regime.
pub fn require_accepted(result: &Value, review: Option<&Value>) -> Result<()> {
    if !applies(result) {
        return Ok(());
    }
    let review = review.ok_or_else(|| {
        CoreError::invalid(
            "Adoção sobre regressão corrente exige julgamento profissional aceito do enquadramento.",
        )
    })?;
    if review["reviewOutcome"]["status"] != "accepted"
        || review["reviewRequirements"] != result["review_requirements"]
    {
        return Err(CoreError::invalid(
            "Julgamento rejeitado ou pendente não abre adoção; resolva as pendências em novo ato.",
        ));
    }
    Ok(())
}
