//! A method-specific declaration, never statistical or professional qualification.
use crate::canonical::canonical_hash;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Contract {
    pub version: String,
    pub sha256: String,
}
pub fn contract() -> Contract {
    Contract {
        version: "1.0.0".into(),
        sha256: canonical_hash(
            &serde_json::from_str::<Value>(include_str!(
                "../../../../protocols/urban-linear-inference/1.0.0.json"
            ))
            .expect("inference protocol"),
        )
        .expect("canonical protocol"),
    }
}
pub fn validate(reference: Option<&Contract>) -> Result<(), String> {
    if reference.is_some_and(|reference| *reference != contract()) {
        return Err("Contrato de inferência com versão ou hash divergente.".into());
    }
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SerialAssumptions {
    pub normal_error_justification: String,
    pub constant_variance_justification: String,
    pub independent_error_justification: String,
}
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SerialScope {
    pub sequence: String,
    pub ordering_key: String,
    pub positions: BTreeMap<String, f64>,
    pub contains_lagged_dependent: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assumptions: Option<SerialAssumptions>,
}
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SerialStatus {
    Undeclared,
    AdmittedScope,
    OutOfScope,
}
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SerialEvidence {
    pub status: SerialStatus,
    pub reason: Option<String>,
    pub ordered_element_ids: Vec<String>,
    pub spacing: Option<f64>,
    pub statistical_qualification: String,
    pub declared_scope: Option<SerialScope>,
}
fn supported(text: &str) -> bool {
    (10..=4000).contains(&text.chars().filter(|c| !c.is_whitespace()).count())
}
pub fn serial(scope: Option<&SerialScope>, ids: Option<&[String]>, count: usize) -> SerialEvidence {
    let mut evidence = SerialEvidence {
        status: SerialStatus::Undeclared,
        reason: Some(
            "Sequência serial não declarada; não inferida da importação nem do ajustado.".into(),
        ),
        ordered_element_ids: vec![],
        spacing: None,
        statistical_qualification: "not_established_by_declaration".into(),
        declared_scope: scope.cloned(),
    };
    let Some(scope) = scope else {
        return evidence;
    };
    evidence.status = SerialStatus::OutOfScope;
    let mut issue = || -> Result<(Vec<String>, f64), String> {
        if scope.sequence.trim().is_empty() || scope.ordering_key.trim().is_empty() {
            return Err("Identifique a sequência e a chave de ordenação serial.".into());
        }
        let ids = ids.ok_or("A sequência serial exige identificadores dos elementos.")?;
        if ids.len() != count
            || scope.positions.len() != count
            || ids.iter().collect::<BTreeSet<_>>().len() != count
            || ids.iter().any(|id| !scope.positions.contains_key(id))
        {
            return Err(
                "A sequência serial deve cobrir exatamente os elementos ativos da amostra.".into(),
            );
        }
        if scope.positions.values().any(|value| !value.is_finite()) {
            return Err("Chave serial não finita.".into());
        }
        let mut ordered: Vec<_> = scope.positions.iter().collect();
        ordered.sort_by(|a, b| a.1.total_cmp(b.1));
        evidence.ordered_element_ids = ordered.iter().map(|(id, _)| (*id).clone()).collect();
        if scope.contains_lagged_dependent {
            return Err(
                "Modelo com dependente defasada está fora do protocolo serial inicial.".into()
            );
        }
        if ordered.windows(2).any(|pair| pair[0].1 == pair[1].1) {
            return Err("A sequência serial possui empate na ordenação.".into());
        }
        if ordered.len() < 2 {
            return Err("Sequência serial insuficiente.".into());
        }
        let spacing = ordered[1].1 - ordered[0].1;
        if !spacing.is_finite()
            || spacing <= 0.
            || ordered.windows(2).any(|pair| {
                let difference = pair[1].1 - pair[0].1;
                (difference - spacing).abs()
                    > 64. * f64::EPSILON * spacing.abs().max(difference.abs())
            })
        {
            return Err("A sequência serial tem espaçamento irregular.".into());
        }
        let assumptions =
            scope.assumptions.as_ref().ok_or("Pressupostos seriais sem sustentação declarada.")?;
        if [
            &assumptions.normal_error_justification,
            &assumptions.constant_variance_justification,
            &assumptions.independent_error_justification,
        ]
        .iter()
        .any(|text| !supported(text))
        {
            return Err("Registre a sustentação específica dos três pressupostos seriais.".into());
        }
        Ok((ordered.into_iter().map(|(id, _)| id.clone()).collect(), spacing))
    };
    match issue() {
        Ok((order, spacing)) => {
            evidence.status = SerialStatus::AdmittedScope;
            evidence.reason = None;
            evidence.ordered_element_ids = order;
            evidence.spacing = Some(spacing);
        }
        Err(reason) => evidence.reason = Some(reason),
    }
    evidence
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Evidence {
    pub contract: Contract,
    pub serial: SerialEvidence,
    pub selection: SelectionEvidence,
}
/// Admits the inference declaration of a request and returns the effective sealed policy.
/// Without the contract, the earlier producer stays literal and no declaration is accepted.
pub fn admit(request: &super::RegressionRequest) -> Result<Option<super::policy::Policy>, String> {
    validate(request.inference_contract.as_ref())?;
    if request.inference_contract.is_none() {
        if request.policy_document.is_some()
            || request.selection_provenance.is_some()
            || request.serial_scope.is_some()
        {
            return Err("Documento de política exige o contrato de inferência.".into());
        }
        return Ok(None);
    }
    let policy =
        super::policy::Policy::resolve(request.policy.as_ref(), request.policy_document.as_ref())?;
    assess(request)?;
    Ok(Some(policy))
}

pub fn assess(request: &super::RegressionRequest) -> Result<Option<Evidence>, String> {
    validate(request.inference_contract.as_ref())?;
    let selection = selection(request)?;
    Ok(request.inference_contract.as_ref().map(|reference| Evidence {
        contract: reference.clone(),
        serial: serial(
            request.serial_scope.as_ref(),
            request.element_ids.as_deref(),
            request.rows.len(),
        ),
        selection,
    }))
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "snake_case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum SelectionDeclaration {
    #[default]
    Unknown,
    PreSpecified {
        justification: String,
        source_reference: String,
    },
    SameSampleMaterialChoice {
        justification: String,
        criteria: Vec<String>,
    },
}
impl SelectionDeclaration {
    pub fn validate(&self) -> Result<(), String> {
        match self {
            Self::Unknown => Ok(()),
            Self::PreSpecified { justification, source_reference }
                if supported(justification)
                    && !source_reference.trim().is_empty()
                    && source_reference.len() <= 4000 =>
            {
                Ok(())
            }
            Self::SameSampleMaterialChoice { justification, criteria }
                if supported(justification)
                    && !criteria.is_empty()
                    && criteria.len() <= 30
                    && criteria.iter().all(|c| !c.trim().is_empty() && c.len() <= 1000) =>
            {
                Ok(())
            }
            _ => {
                Err("A declaração de seleção exige proveniência e sustentação específicas.".into())
            }
        }
    }
}
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Configuration {
    pub selection: SelectionDeclaration,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub serial: Option<SerialScope>,
}
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SelectionProvenance {
    pub declaration: SelectionDeclaration,
    pub model_hash: String,
    pub estimation_sample_hash: String,
    pub known_same_sample_selection: bool,
}
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SelectionEvidence {
    pub provenance: SelectionProvenance,
    pub pre_specified_scope: bool,
    pub qualification: String,
    pub reason: Option<String>,
}
pub fn sample_hash(request: &super::RegressionRequest) -> Result<String, String> {
    let mut rows:Vec<_>=request.rows.iter().enumerate().map(|(index,row)|serde_json::json!({"element_id":request.element_ids.as_ref().and_then(|ids|ids.get(index)),"values":row})).collect();
    if request.element_ids.is_some() {
        rows.sort_by(|a, b| a["element_id"].as_str().cmp(&b["element_id"].as_str()));
    }
    canonical_hash(
        &serde_json::json!({"dependent_variable":request.dependent_variable,"rows":rows}),
    )
    .map_err(|e| e.to_string())
}
pub fn model_hash(request: &super::RegressionRequest) -> Result<String, String> {
    let transformations: BTreeMap<_, _> = request
        .independent_variables
        .iter()
        .map(|key| {
            (key, request.transformations.get(key).map(String::as_str).unwrap_or("identity"))
        })
        .collect();
    canonical_hash(&serde_json::json!({"dependent_variable":request.dependent_variable,"dependent_transformation":request.dependent_transformation,"independent_variables":request.independent_variables,"transformations":transformations})).map_err(|e|e.to_string())
}
pub fn provenance(
    request: &super::RegressionRequest,
    declaration: SelectionDeclaration,
    known_same_sample_selection: bool,
) -> Result<SelectionProvenance, String> {
    Ok(SelectionProvenance {
        declaration,
        model_hash: model_hash(request)?,
        estimation_sample_hash: sample_hash(request)?,
        known_same_sample_selection,
    })
}
fn selection(request: &super::RegressionRequest) -> Result<SelectionEvidence, String> {
    let declared = request.selection_provenance.clone().unwrap_or(provenance(
        request,
        SelectionDeclaration::Unknown,
        false,
    )?);
    declared.declaration.validate()?;
    if declared.model_hash != model_hash(request)?
        || declared.estimation_sample_hash != sample_hash(request)?
    {
        return Err("Proveniência da seleção diverge do modelo ou da amostra de estimação.".into());
    }
    let pre_specified = matches!(declared.declaration, SelectionDeclaration::PreSpecified { .. });
    if pre_specified && declared.known_same_sample_selection {
        return Err("Modelo previamente especificado contradiz seleção material conhecida na mesma amostra.".into());
    }
    let reason = if declared.known_same_sample_selection
        || matches!(declared.declaration, SelectionDeclaration::SameSampleMaterialChoice { .. })
    {
        Some("Seleção material na mesma amostra permanece fora da garantia da família pré-especificada; reexecução não altera a proveniência.".into())
    } else if !pre_specified {
        Some("Origem desconhecida não sustenta modelo previamente especificado.".into())
    } else {
        Some("A declaração prévia exige qualificação independente; não prova os pressupostos ou a elegibilidade de uma família.".into())
    };
    Ok(SelectionEvidence {
        provenance: declared,
        pre_specified_scope: pre_specified,
        qualification: "not_established_by_declaration".into(),
        reason,
    })
}
