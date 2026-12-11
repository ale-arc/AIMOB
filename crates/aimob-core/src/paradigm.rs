//! Situação paradigma declarada para o avaliando, com hipóteses, justificativa e acordo com o contratante.
//!
//! NBR 14653-1 corrigida/2019, 6.3.1 e 6.9. A situação paradigma é sempre declarada: nunca é inferida
//! de vistoria não realizada nem da falta de dados do avaliando.

use crate::{
    CoreError, Result,
    domain::Document,
    dossier::{date, text},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use uuid::Uuid;

pub const PENDING_AGREEMENT: &str = "Acordo da situação paradigma não registrado";

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ParadigmSituation {
    pub kind: ParadigmKind,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hypotheses: Vec<VariableHypothesis>,
    pub justification: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agreement: Option<ClientAgreement>,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ParadigmKind {
    Hypothetical,
    Virtual,
}

impl ParadigmKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Hypothetical => "hipotética",
            Self::Virtual => "virtual",
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VariableHypothesis {
    pub variable_key: String,
    pub hypothesis: String,
}

/// Acordo com o contratante sobre a situação paradigma.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClientAgreement {
    pub party: String,
    pub agreed_at: String,
    pub terms: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub evidence_ids: Vec<Uuid>,
}

/// Validates the paradigm declaration of one subject.
pub fn validate(paradigm: &ParadigmSituation, subject_id: Uuid, document: &Document) -> Result<()> {
    text(&paradigm.justification)?;
    crate::domain::justification(&paradigm.justification).map_err(|_| {
        CoreError::invalid(
            "Situação paradigma exige justificativa profissional com 10 a 4000 caracteres não brancos.",
        )
    })?;
    let mut keys = BTreeSet::new();
    for hypothesis in &paradigm.hypotheses {
        text(&hypothesis.hypothesis)?;
        if !document.variables.iter().any(|v| v.key == hypothesis.variable_key) {
            return Err(CoreError::invalid("Hipótese do paradigma cita variável inexistente."));
        }
        if !keys.insert(&hypothesis.variable_key) {
            return Err(CoreError::invalid(
                "Hipótese do paradigma repetida para a mesma variável.",
            ));
        }
        if hypothesis.hypothesis.trim().is_empty() {
            return Err(CoreError::invalid("Hipótese do paradigma sem descrição."));
        }
    }
    if let Some(agreement) = &paradigm.agreement {
        validate_agreement(agreement, subject_id, document)?;
    }
    Ok(())
}

fn validate_agreement(
    agreement: &ClientAgreement,
    subject_id: Uuid,
    document: &Document,
) -> Result<()> {
    for value in [&agreement.party, &agreement.terms] {
        text(value)?;
    }
    if agreement.party.trim().is_empty() {
        return Err(CoreError::invalid("Acordo da situação paradigma exige a parte contratante."));
    }
    if agreement.agreed_at.trim().is_empty() {
        return Err(CoreError::invalid("Acordo da situação paradigma exige a data."));
    }
    date(&agreement.agreed_at)?;
    if agreement.terms.trim().is_empty() {
        return Err(CoreError::invalid("Acordo da situação paradigma exige os termos."));
    }
    let unique: BTreeSet<_> = agreement.evidence_ids.iter().collect();
    if unique.len() != agreement.evidence_ids.len()
        || agreement.evidence_ids.iter().any(|id| {
            !document.evidence.iter().any(|e| &e.id == id && e.subject_ids.contains(&subject_id))
        })
    {
        return Err(CoreError::invalid("Evidência do acordo não pertence ao avaliando."));
    }
    Ok(())
}
