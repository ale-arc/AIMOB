//! Vistoria do avaliando: estado, escopo (completa ou parcial) e vistoriador.
//!
//! NBR 14653-1 corrigida/2019, 6.3.1 e 6.3.3; NBR 14653-2:2011, 7.3.5.2. `performed` continua sendo o
//! único estado de vistoria realizada; nenhuma conversão automática existe entre os estados.

use crate::{CoreError, Result, domain::Document, dossier::text};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use uuid::Uuid;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Inspection {
    pub status: InspectionStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub performed_at: Option<String>,
    pub responsible: String,
    pub reason: String,
    pub limitations: String,
    pub evidence_ids: Vec<Uuid>,
    /// Escopo da vistoria realizada. Ausente em revisões gravadas antes da modalidade existir.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scope: Option<InspectionScope>,
    /// Quem vistoriou e seu vínculo com o responsável técnico do laudo.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inspector: Option<Inspector>,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum InspectionStatus {
    Performed,
    NotPerformed,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct InspectionScope {
    pub kind: ScopeKind,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub access: Vec<AccessMode>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub interior_justification: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub alternative_sources: String,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ScopeKind {
    Full,
    Partial,
}

/// Forma de acesso de uma vistoria parcial.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum AccessMode {
    Exterior,
    CommonAreas,
    OtherUnit,
    ProvidedInteriorDescription,
}

impl AccessMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Exterior => "exterior do imóvel",
            Self::CommonAreas => "áreas comuns",
            Self::OtherUnit => "outra unidade do mesmo empreendimento",
            Self::ProvidedInteriorDescription => "descrição interna fornecida por terceiro",
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Inspector {
    /// Verdadeiro quando quem vistoriou é o responsável técnico do laudo.
    pub responsible_technician: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub registration: String,
}

impl Inspector {
    /// Identificação de quem vistoriou quando não é o responsável técnico.
    pub fn identification(&self) -> String {
        if self.registration.trim().is_empty() {
            self.name.trim().to_string()
        } else {
            format!("{} ({})", self.name.trim(), self.registration.trim())
        }
    }
}

fn required(value: &str, message: &str) -> Result<()> {
    if value.trim().is_empty() {
        return Err(CoreError::invalid(message));
    }
    Ok(())
}

/// Validates one subject inspection against its state, scope, inspector, and evidence links.
pub fn validate(inspection: &Inspection, subject_id: Uuid, document: &Document) -> Result<()> {
    for value in [&inspection.responsible, &inspection.reason, &inspection.limitations] {
        text(value)?;
    }
    required(&inspection.responsible, "Vistoria exige responsável.")?;
    match inspection.status {
        InspectionStatus::Performed => {
            crate::dossier::date(
                inspection
                    .performed_at
                    .as_deref()
                    .ok_or_else(|| CoreError::invalid("Vistoria realizada exige data efetiva."))?,
            )?;
            if inspection.evidence_ids.is_empty() {
                return Err(CoreError::invalid("Vistoria realizada exige evidências."));
            }
            if let Some(scope) = &inspection.scope {
                validate_scope(scope)?;
            }
            if let Some(inspector) = &inspection.inspector {
                validate_inspector(inspector)?;
            }
        }
        InspectionStatus::NotPerformed => {
            crate::domain::justification(&inspection.reason)?;
            if inspection.performed_at.is_some() || inspection.limitations.trim().is_empty() {
                return Err(CoreError::invalid(
                    "Vistoria não realizada exige motivo e limitação, sem data de visita.",
                ));
            }
            if inspection.scope.is_some() || inspection.inspector.is_some() {
                return Err(CoreError::invalid(
                    "Vistoria não realizada não declara escopo nem vistoriador.",
                ));
            }
        }
    }
    let unique: BTreeSet<_> = inspection.evidence_ids.iter().collect();
    if unique.len() != inspection.evidence_ids.len()
        || inspection.evidence_ids.iter().any(|id| {
            !document.evidence.iter().any(|e| &e.id == id && e.subject_ids.contains(&subject_id))
        })
    {
        return Err(CoreError::invalid("Evidência da vistoria não pertence ao avaliando."));
    }
    Ok(())
}

fn validate_scope(scope: &InspectionScope) -> Result<()> {
    text(&scope.interior_justification)?;
    text(&scope.alternative_sources)?;
    match scope.kind {
        ScopeKind::Full => {
            if !scope.access.is_empty()
                || !scope.interior_justification.is_empty()
                || !scope.alternative_sources.is_empty()
            {
                return Err(CoreError::invalid(
                    "Vistoria completa não declara formas de acesso, justificativa nem fontes alternativas.",
                ));
            }
        }
        ScopeKind::Partial => {
            if scope.access.is_empty() {
                return Err(CoreError::invalid(
                    "Vistoria parcial exige ao menos uma forma de acesso.",
                ));
            }
            let unique: BTreeSet<_> = scope.access.iter().collect();
            if unique.len() != scope.access.len() {
                return Err(CoreError::invalid("Forma de acesso da vistoria parcial repetida."));
            }
            required(
                &scope.interior_justification,
                "Vistoria parcial exige a justificativa da falta de acesso interno.",
            )?;
            required(
                &scope.alternative_sources,
                "Vistoria parcial exige as fontes alternativas usadas.",
            )?;
        }
    }
    Ok(())
}

fn validate_inspector(inspector: &Inspector) -> Result<()> {
    text(&inspector.name)?;
    text(&inspector.registration)?;
    if !inspector.responsible_technician {
        required(
            &inspector.name,
            "Vistoria feita por pessoa diferente do responsável técnico exige a identificação do vistoriador.",
        )?;
    }
    Ok(())
}

/// Refuses turning a `not_performed` record into `performed` by reusing what was not a visit.
///
/// A new visit needs its own date (absent in `not_performed`), at least one evidence not linked
/// to the previous record, and findings that do not copy its reason or limitation.
pub fn validate_transition(current: &Inspection, previous: Option<&Inspection>) -> Result<()> {
    let Some(previous) = previous else {
        return Ok(());
    };
    if previous.status != InspectionStatus::NotPerformed
        || current.status != InspectionStatus::Performed
    {
        return Ok(());
    }
    if current.evidence_ids.iter().all(|id| previous.evidence_ids.contains(id)) {
        return Err(CoreError::invalid(
            "Vistoria antes registrada como não realizada exige novas evidências da visita.",
        ));
    }
    let copied = |now: &str, before: &str| !before.trim().is_empty() && now.trim() == before.trim();
    if copied(&current.reason, &previous.reason)
        || copied(&current.limitations, &previous.limitations)
    {
        return Err(CoreError::invalid(
            "Vistoria realizada não reaproveita motivo ou limitação do registro de não realização.",
        ));
    }
    Ok(())
}
