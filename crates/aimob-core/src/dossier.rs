use crate::{
    CoreError, Result,
    characterization::{self, GuideEntry, GuideSection, ValueOrigin},
    domain::Document,
    inspection,
    models::Artifact,
    paradigm::{self, ParadigmSituation},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use uuid::Uuid;

pub use crate::inspection::{Inspection, InspectionStatus};

pub const PENDING_NOT_PERFORMED_WITHOUT_PARADIGM: &str =
    "Vistoria não realizada sem situação paradigma declarada";

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Requester {
    pub name: String,
    pub identification: String,
    pub contact: String,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Statement {
    pub text: String,
    pub subject_ids: Vec<Uuid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author_id: Option<Uuid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recorded_at: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Characterization {
    pub address: String,
    pub registration: String,
    pub documentary_description: String,
    pub physical_description: String,
    pub occupation: String,
    /// Seções do roteiro de caracterização; vazio em revisões anteriores ao roteiro.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub sections: BTreeMap<GuideSection, GuideEntry>,
    /// Origem do valor do avaliando por chave de variável.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub value_origins: BTreeMap<String, ValueOrigin>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SubjectDossier {
    pub characterization: Characterization,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inspection: Option<Inspection>,
    /// Situação paradigma declarada; nunca inferida.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paradigm: Option<ParadigmSituation>,
    pub assumptions: String,
    pub limitations: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author_id: Option<Uuid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recorded_at: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EvidenceReference {
    pub id: Uuid,
    pub appraisal_id: Uuid,
    pub subject_ids: Vec<Uuid>,
    pub created_revision: i32,
    pub original_name: String,
    pub origin: String,
    pub recorded_at: String,
    pub artifact: Artifact,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct QualitativeScale {
    pub description: String,
    pub criteria: String,
    pub source: String,
    pub codes: Vec<ScaleCode>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ScaleCode {
    pub value: f64,
    pub meaning: String,
}

/// Validates a YYYY-MM-DD calendar date.
pub fn date(value: &str) -> Result<()> {
    let parsed = crate::calendar::CivilDate::parse(value)
        .ok_or_else(|| CoreError::invalid("Data inválida no dossiê."))?;
    if parsed.to_string() != value {
        return Err(CoreError::invalid("Use data no formato AAAA-MM-DD."));
    }
    Ok(())
}

pub(crate) fn text(value: &str) -> Result<()> {
    if value.chars().count() > 12000 {
        return Err(CoreError::invalid("Texto técnico excede 12000 caracteres."));
    }
    Ok(())
}

/// Validates that target subject identifiers exist in the document and are unique.
pub fn targets(ids: &[Uuid], document: &Document) -> Result<()> {
    let unique: BTreeSet<_> = ids.iter().collect();
    if ids.is_empty()
        || unique.len() != ids.len()
        || ids.iter().any(|id| !document.subjects.iter().any(|s| &s.id == id))
    {
        return Err(CoreError::invalid(
            "Declare avaliandos existentes e únicos para a aplicabilidade.",
        ));
    }
    Ok(())
}

/// Validates all dossier sections, evidence links, qualitative scales, and subject inspections.
pub fn validate(document: &Document) -> Result<()> {
    if let Some(requester) = &document.requester {
        if requester.name.trim().is_empty() {
            return Err(CoreError::invalid("Informe o nome do solicitante."));
        }
        for value in [&requester.name, &requester.identification, &requester.contact] {
            text(value)?;
        }
    }
    for statement in
        [&document.market_diagnosis, &document.shared_assumptions, &document.shared_limitations]
            .into_iter()
            .flatten()
    {
        targets(&statement.subject_ids, document)?;
        text(&statement.text)?;
        if statement.text.trim().is_empty() {
            return Err(CoreError::invalid("Manifestação técnica vazia."));
        }
    }
    if document.evidence.len() > 100 {
        return Err(CoreError::invalid("No máximo 100 evidências por revisão."));
    }
    let mut evidence_ids = BTreeSet::new();
    for evidence in &document.evidence {
        targets(&evidence.subject_ids, document)?;
        if !evidence_ids.insert(evidence.id) {
            return Err(CoreError::invalid("Evidência duplicada."));
        }
    }
    validate_scales(document)?;
    validate_subject_dossiers(document)?;
    Ok(())
}

fn validate_scales(document: &Document) -> Result<()> {
    for variable in std::iter::once(&document.dependent).chain(&document.variables) {
        let Some(scale) = &variable.scale else {
            continue;
        };
        for value in [&scale.description, &scale.criteria, &scale.source] {
            text(value)?;
        }
        if scale.description.trim().is_empty()
            || scale.criteria.trim().is_empty()
            || scale.source.trim().is_empty()
            || scale.codes.len() > 250
        {
            return Err(CoreError::invalid("Escala exige descrição, critérios e fonte."));
        }
        let mut codes = BTreeSet::new();
        for code in &scale.codes {
            if !code.value.is_finite()
                || code.meaning.trim().is_empty()
                || !codes.insert(code.value.to_string())
            {
                return Err(CoreError::invalid(
                    "Códigos da escala devem ser finitos, únicos e identificados.",
                ));
            }
            text(&code.meaning)?;
        }
        if ["allocated_code", "adjusted_code", "dichotomous"]
            .contains(&variable.representation.as_str())
        {
            if scale.codes.is_empty() {
                return Err(CoreError::invalid("Escala codificada exige significado dos códigos."));
            }
            for values in document
                .subjects
                .iter()
                .map(|s| &s.values)
                .chain(document.sample.iter().map(|s| &s.values))
            {
                if values
                    .get(&variable.key)
                    .is_some_and(|value| !scale.codes.iter().any(|code| &code.value == value))
                {
                    return Err(CoreError::invalid("Valor não declarado na escala qualitativa."));
                }
            }
        }
    }
    Ok(())
}

fn validate_subject_dossiers(document: &Document) -> Result<()> {
    for subject in &document.subjects {
        let Some(dossier) = &subject.dossier else {
            continue;
        };
        let c = &dossier.characterization;
        for value in [
            &c.address,
            &c.registration,
            &c.documentary_description,
            &c.physical_description,
            &c.occupation,
            &dossier.assumptions,
            &dossier.limitations,
        ] {
            text(value)?;
        }
        if let Some(inspection) = &dossier.inspection {
            inspection::validate(inspection, subject.id, document)?;
        }
        if let Some(paradigm) = &dossier.paradigm {
            paradigm::validate(paradigm, subject.id, document)?;
        }
        characterization::validate(
            &c.sections,
            &c.value_origins,
            dossier.paradigm.is_some(),
            document,
        )?;
    }
    Ok(())
}

/// Validates what a new revision may change relative to the previous one, subject by subject.
pub fn validate_revision(document: &Document, previous: &Document) -> Result<()> {
    for subject in &document.subjects {
        let Some(current) = subject.dossier.as_ref().and_then(|d| d.inspection.as_ref()) else {
            continue;
        };
        let prior = previous
            .subjects
            .iter()
            .find(|s| s.id == subject.id)
            .and_then(|s| s.dossier.as_ref())
            .and_then(|d| d.inspection.as_ref());
        inspection::validate_transition(current, prior)?;
    }
    Ok(())
}

/// Stamps `recorded_at` timestamps for modified dossier statements and subject dossiers.
pub fn stamp_timestamps(document: &mut Document, previous: Option<&Document>) {
    let now = crate::calendar::now_rfc3339();
    fn stamp(statement: &mut Option<Statement>, previous: Option<&Statement>, now: &str) {
        if let Some(s) = statement {
            if previous.is_some_and(|p| p.text == s.text && p.subject_ids == s.subject_ids) {
                s.author_id = previous.and_then(|p| p.author_id);
                s.recorded_at = previous.and_then(|p| p.recorded_at.clone());
            } else {
                s.author_id = None;
                s.recorded_at = Some(now.into());
            }
        }
    }
    stamp(&mut document.market_diagnosis, previous.and_then(|p| p.market_diagnosis.as_ref()), &now);
    stamp(
        &mut document.shared_assumptions,
        previous.and_then(|p| p.shared_assumptions.as_ref()),
        &now,
    );
    stamp(
        &mut document.shared_limitations,
        previous.and_then(|p| p.shared_limitations.as_ref()),
        &now,
    );
    for subject in &mut document.subjects {
        if let Some(dossier) = &mut subject.dossier {
            let prior = previous
                .and_then(|p| p.subjects.iter().find(|s| s.id == subject.id))
                .and_then(|s| s.dossier.as_ref());
            if prior.is_some_and(|p| {
                p.characterization == dossier.characterization
                    && p.inspection == dossier.inspection
                    && p.paradigm == dossier.paradigm
                    && p.assumptions == dossier.assumptions
                    && p.limitations == dossier.limitations
            }) {
                dossier.author_id = prior.and_then(|p| p.author_id);
                dossier.recorded_at = prior.and_then(|p| p.recorded_at.clone());
            } else {
                dossier.author_id = None;
                dossier.recorded_at = Some(now.clone());
            }
        }
    }
}

/// Identities around one inspection: who recorded it and who inspected, relative to the technician.
fn inspection_parties(inspection: &Inspection) -> Value {
    let inspector = inspection.inspector.as_ref();
    json!({
        "recordedBy": inspection.responsible,
        "inspectorIsResponsibleTechnician": inspector.map(|i| i.responsible_technician),
        "inspector": inspector.filter(|i| !i.responsible_technician).map(|i| i.identification()),
    })
}

/// Projects the sealed dossier state and pending items for a single subject property.
pub fn projection(document: &Document, subject_id: Uuid) -> Result<Value> {
    let subject = document
        .subjects
        .iter()
        .find(|s| s.id == subject_id)
        .ok_or_else(|| CoreError::invalid("Avaliando ausente da revisão."))?;
    let dossier = subject.dossier.as_ref();
    let scoped = |statement: &Option<Statement>| {
        statement.as_ref().filter(|s| s.subject_ids.contains(&subject_id)).map(|s| s.text.clone())
    };
    let diagnosis = scoped(&document.market_diagnosis);
    let mut pending = Vec::new();
    if document.requester.is_none() {
        pending.push("Solicitante não informado".to_string());
    }
    if dossier.is_none_or(|d| {
        d.characterization.documentary_description.trim().is_empty()
            || d.characterization.physical_description.trim().is_empty()
            || d.characterization.address.trim().is_empty()
    }) {
        pending.push("Caracterização incompleta".into());
    }
    let no_sections = BTreeMap::new();
    pending.extend(characterization::pending(
        dossier.map_or(&no_sections, |d| &d.characterization.sections),
    ));
    let inspection = dossier.and_then(|d| d.inspection.as_ref());
    let paradigm = dossier.and_then(|d| d.paradigm.as_ref());
    match inspection {
        None => pending.push("Vistoria não registrada".into()),
        Some(i) if i.status == InspectionStatus::NotPerformed && paradigm.is_none() => {
            pending.push(PENDING_NOT_PERFORMED_WITHOUT_PARADIGM.into());
        }
        Some(_) => {}
    }
    if paradigm.is_some_and(|p| p.agreement.is_none()) {
        pending.push(paradigm::PENDING_AGREEMENT.into());
    }
    if diagnosis.is_none() {
        pending.push("Diagnóstico de mercado não informado para o avaliando".into());
    }
    if dossier.is_none_or(|d| d.assumptions.trim().is_empty())
        && scoped(&document.shared_assumptions).is_none()
    {
        pending.push("Pressupostos não registrados".into());
    }
    if dossier.is_none_or(|d| d.limitations.trim().is_empty())
        && scoped(&document.shared_limitations).is_none()
    {
        pending.push("Condições limitantes não registradas".into());
    }
    if !document.evidence.iter().any(|e| e.subject_ids.contains(&subject_id)) {
        pending.push("Evidências não vinculadas ao avaliando".into());
    }
    for comparable in &document.sample {
        if comparable.source.trim().is_empty()
            || comparable.collected_at.is_none()
            || comparable.data_nature.is_none()
        {
            pending.push(format!("Proveniência incompleta: {}", comparable.id));
        }
    }
    pending.extend(crate::variables::interaction_pending(document));
    for variable in &document.variables {
        // Text identifies data and derived dummies carry their category: neither has a scale.
        if !["quantitative", "text"].contains(&variable.representation.as_str())
            && variable.derivation.is_none()
            && variable.scale.is_none()
        {
            pending.push(format!("Critérios/escala não registrados: {}", variable.label));
        }
    }
    Ok(json!({
        "subjectId": subject_id,
        "requester": document.requester,
        "dossier": dossier,
        "inspectionParties": inspection.map(inspection_parties),
        "marketDiagnosis": diagnosis,
        "sharedAssumptions": scoped(&document.shared_assumptions),
        "sharedLimitations": scoped(&document.shared_limitations),
        "evidence": document.evidence.iter().filter(|e| e.subject_ids.contains(&subject_id)).collect::<Vec<_>>(),
        "pending": pending,
    }))
}
