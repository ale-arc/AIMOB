//! Premissas monetárias e cronograma de renda do caso (R1, `urban-income-schedule@1.0.0`).
//!
//! O cronograma é parte do documento do caso: cada alteração é uma nova revisão selada, e as
//! revisões e execuções anteriores ficam como estão. O núcleo confere o que o motor não vê: a
//! data-base do caso e as evidências do próprio caso que as fontes citam.

use crate::{CoreError, Result, domain::Document};
/// Tipos do contrato, reexportados para os adapters de transporte.
pub use aimob_engine::financial::income::schedule::{Projection, Schedule};

use aimob_engine::financial::income::SourceEvidence;
use std::collections::BTreeSet;

fn sources(schedule: &Schedule) -> impl Iterator<Item = &SourceEvidence> {
    std::iter::once(&schedule.flows_source)
        .chain(schedule.discount_rate.iter().map(|rate| &rate.source))
        .chain(
            schedule
                .discount_rate
                .iter()
                .filter_map(|rate| rate.nonpositive_justification.as_ref()),
        )
        .chain(schedule.capitalization_rate.iter().map(|rate| &rate.0.source))
}

/// Confere e projeta o cronograma declarado no documento.
pub fn project(document: &Document, schedule: &Schedule) -> Result<Projection> {
    if schedule.monetary_basis.base_date != document.base_date {
        return Err(CoreError::invalid(
            "A data-base do cronograma de renda deve ser a data-base do caso.",
        ));
    }
    let evidence: BTreeSet<String> =
        document.evidence.iter().map(|item| item.id.to_string()).collect();
    if sources(schedule).flat_map(|source| &source.evidence_ids).any(|id| !evidence.contains(id)) {
        return Err(CoreError::invalid(
            "A fonte de uma premissa de renda cita evidência que não está neste caso.",
        ));
    }
    schedule.project().map_err(|error| CoreError::invalid(error.to_string()))
}

/// Valida o cronograma do documento, quando houver, antes de gravar a revisão.
pub fn validate(document: &Document) -> Result<()> {
    document.income_schedule.as_ref().map(|schedule| project(document, schedule)).transpose()?;
    Ok(())
}

/// Projeção do cronograma de uma revisão; recusa quando o caso não declara cronograma.
pub fn projection(document: &Document) -> Result<Projection> {
    let schedule = document
        .income_schedule
        .as_ref()
        .ok_or_else(|| CoreError::invalid("Declare as premissas e o cronograma de renda."))?;
    project(document, schedule)
}
