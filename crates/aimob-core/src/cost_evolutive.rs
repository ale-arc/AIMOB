//! Método evolutivo do caso (C3, `urban-cost-evolutive@1.0.0`): terreno, custo de reedição e
//! fator de comercialização.
//!
//! A declaração é parte do documento: cada alteração é uma nova revisão selada, e as revisões,
//! decisões e execuções anteriores ficam como estão. O motor calcula os cenários sobre a
//! composição e a depreciação da mesma revisão. O núcleo confere o que o motor não vê: as
//! evidências do caso e, no terreno de fonte interna, a decisão selada de que os fatos declarados
//! foram copiados. O vínculo é conferido quando entra ou muda; depois disso a revisão conserva os
//! fatos, mesmo que a avaliação do terreno seja excluída.

use crate::{
    CoreError, Result,
    case_binding::Front,
    decisions::VerifiedDecision,
    domain::Document,
    models::{AppraisalRevision, Decision},
    sealed_analysis::SealedAnalysis,
};
/// Tipos do contrato, reexportados para os adapters de transporte.
pub use aimob_engine::financial::cost::evolutive::{AdoptedDecision, Analysis, Evolutive};
use aimob_engine::financial::cost::evolutive::{CaseImprovements, LandOrigin};
use aimob_engine::report::cost_evolutive_document;
use serde_json::Value;
use uuid::Uuid;

/// Análise do evolutivo com os selos da revisão.
pub type EvolutiveReport = SealedAnalysis<Analysis>;

/// Confere o evolutivo contra o caso e calcula os cenários.
pub fn analyze(document: &Document, evolutive: &Evolutive) -> Result<Analysis> {
    Front::Cost.check_evidence(document, evolutive.evidence_ids())?;
    let improvements = match (&document.cost_composition, &document.cost_depreciation) {
        (Some(composition), Some(depreciation)) => {
            Some(CaseImprovements { composition, depreciation })
        }
        _ => None,
    };
    evolutive
        .analyze(&document.base_date, improvements)
        .map_err(|error| CoreError::invalid(error.to_string()))
}

/// Valida o evolutivo do documento, quando houver, antes de gravar a revisão.
pub fn validate(document: &Document) -> Result<()> {
    document.cost_evolutive.as_ref().map(|item| analyze(document, item)).transpose()?;
    Ok(())
}

/// Análise selada de uma revisão; recusa quando o caso não declara o evolutivo.
pub fn report(revision: &AppraisalRevision) -> Result<EvolutiveReport> {
    let evolutive = revision.document.cost_evolutive.as_ref().ok_or_else(|| {
        CoreError::invalid("Declare o terreno e os cenários do método evolutivo.")
    })?;
    SealedAnalysis::of(revision, analyze(&revision.document, evolutive)?)
}

/// DOCX determinístico do laudo do evolutivo de uma revisão selada.
pub fn docx(revision: &AppraisalRevision) -> Result<Vec<u8>> {
    report(revision)?.docx(cost_evolutive_document::render)
}

/// Categoria da variável dependente que vale como terreno: valor total, nunca unitário.
pub(crate) const LAND_CATEGORY: &str = "total";

fn grade(decision: &Decision) -> Option<u8> {
    match decision.document["framingReview"]["document"]["framing"]["final_grade"].as_str()? {
        "I" => Some(1),
        "II" => Some(2),
        "III" => Some(3),
        _ => None,
    }
}

/// Fatos que o evolutivo congela de uma decisão selada; recusa a que não vale como terreno.
///
/// Só entra valor total em reais: converter um valor unitário seria uma conta que a decisão não
/// adotou.
pub fn adopted_land(verified: &VerifiedDecision) -> Result<AdoptedDecision> {
    let VerifiedDecision { decision, document, frozen } = verified;
    if document.dependent_category.as_deref() != Some(LAND_CATEGORY)
        || !matches!(document.dependent.unit.trim(), "R$" | "BRL")
    {
        return Err(CoreError::invalid(
            "O terreno interno exige decisão sobre valor total em R$; valor unitário não é \
             convertido.",
        ));
    }
    let text = |value: &Value| value.as_str().map(String::from);
    let body = &decision.document;
    (|| {
        Some(AdoptedDecision {
            appraisal_id: decision.appraisal_id.to_string(),
            appraisal_title: document.title.clone(),
            decision_id: decision.id.to_string(),
            decision_hash: decision.hash.clone(),
            execution_id: decision.execution_id.to_string(),
            result_hash: frozen.execution.result_hash.clone()?,
            snapshot_hash: frozen.execution.snapshot_hash.clone(),
            subject_id: decision.subject_id.to_string(),
            subject_designation: text(&body["subject"]["designation"])?,
            base_date: document.base_date.clone(),
            value: text(&body["value"])?,
            foundation_grade: grade(decision),
            professional_name: text(&body["professionalName"])?,
            professional_registration: text(&body["professionalRegistration"])?,
        })
    })()
    .ok_or_else(|| CoreError::invalid("Decisão do terreno sem os fatos do registro."))
}

fn internal_lands(document: &Document) -> impl Iterator<Item = &AdoptedDecision> {
    document.cost_evolutive.iter().flat_map(|evolutive| &evolutive.lands).filter_map(|land| {
        match &land.origin {
            LandOrigin::Internal { decision } => Some(decision.as_ref()),
            LandOrigin::External { .. } => None,
        }
    })
}

/// Confere os terrenos internos novos ou alterados com a decisão selada que citam.
pub fn validate_new(
    previous: Option<&Document>,
    next: &Document,
    load: impl Fn(Uuid, Uuid) -> Result<VerifiedDecision>,
) -> Result<()> {
    let kept: Vec<_> = previous.into_iter().flat_map(internal_lands).collect();
    for declared in internal_lands(next).filter(|land| !kept.contains(land)) {
        let id = |value: &str| {
            Uuid::parse_str(value)
                .map_err(|_| CoreError::invalid("Identidade inválida na decisão do terreno."))
        };
        let verified = load(id(&declared.appraisal_id)?, id(&declared.decision_id)?)?;
        if adopted_land(&verified)? != *declared {
            return Err(CoreError::invalid(
                "Os fatos do terreno interno divergem da decisão adotada que ele cita.",
            ));
        }
    }
    Ok(())
}
