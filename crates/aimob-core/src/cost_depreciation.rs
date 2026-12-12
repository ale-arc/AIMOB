//! Depreciação e base de reedição das benfeitorias do caso (C2, `urban-cost-depreciation@1.0.0`).
//!
//! A depreciação é parte do documento do caso, ao lado da composição do custo (C1) que ela
//! deprecia: cada alteração é uma nova revisão selada, e as revisões e execuções anteriores ficam
//! como estão. O núcleo confere o que o motor não vê, as evidências do próprio caso citadas; o
//! motor deduz a perda da reprodução da mesma revisão e compõe o custo de reedição, sem terreno e
//! sem habilitar adoção.

use crate::{
    CoreError, Result, cost_composition, domain::Document, models::AppraisalRevision,
    sealed_analysis::SealedAnalysis,
};
/// Tipos do contrato, reexportados para os adapters de transporte.
pub use aimob_engine::financial::cost::depreciation::{Depreciation, Reedition};
use aimob_engine::report::cost_depreciation_document::{self, ReeditionMemory};

/// Confere e deduz a depreciação declarada da composição do documento.
pub fn reedit(document: &Document, depreciation: &Depreciation) -> Result<Reedition> {
    let composition = document.cost_composition.as_ref().ok_or_else(|| {
        CoreError::invalid(
            "A depreciação deduz a reprodução do caso; declare a composição do custo.",
        )
    })?;
    cost_composition::check_evidence(document, depreciation.evidence_ids())?;
    depreciation.reedit(composition).map_err(|error| CoreError::invalid(error.to_string()))
}

/// Valida a depreciação do documento, quando houver, antes de gravar a revisão.
pub fn validate(document: &Document) -> Result<()> {
    document.cost_depreciation.as_ref().map(|item| reedit(document, item)).transpose()?;
    Ok(())
}

/// Custo de reedição de uma revisão; recusa quando o caso não declara a depreciação.
pub fn reedition(document: &Document) -> Result<Reedition> {
    let depreciation = document
        .cost_depreciation
        .as_ref()
        .ok_or_else(|| CoreError::invalid("Declare a depreciação das benfeitorias."))?;
    reedit(document, depreciation)
}

/// DOCX determinístico da memória de custo de reedição de uma revisão selada.
pub fn docx(revision: &AppraisalRevision) -> Result<Vec<u8>> {
    let reedition = reedition(&revision.document)?;
    let (Some(composition), Some(depreciation)) =
        (&revision.document.cost_composition, &revision.document.cost_depreciation)
    else {
        return Err(CoreError::invalid("Declare a composição e a depreciação do custo."));
    };
    let memory = ReeditionMemory {
        composition: composition.clone(),
        depreciation: depreciation.clone(),
        reedition,
    };
    SealedAnalysis::of(revision, memory)?.docx(cost_depreciation_document::render)
}
