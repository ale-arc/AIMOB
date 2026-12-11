//! Premissas monetárias e cronograma de renda do caso (R1, `urban-income-schedule@1.0.0`).
//!
//! O cronograma é parte do documento do caso: cada alteração é uma nova revisão selada, e as
//! revisões e execuções anteriores ficam como estão. O núcleo confere o que o motor não vê: a
//! data-base do caso e as evidências do próprio caso que as fontes citam.

use crate::{CoreError, Result, domain::Document};
/// Tipos do contrato, reexportados para os adapters de transporte.
pub use aimob_engine::financial::income::schedule::{Projection, Schedule};

use aimob_engine::financial::income::{MonetaryBasis, SourceEvidence};
use std::collections::BTreeSet;

/// Confere o que o motor não vê nas premissas de renda: a data-base do caso e as evidências do
/// próprio caso citadas pelas fontes. Comum a todas as famílias de renda.
pub(crate) fn bind_to_case<'a>(
    document: &Document,
    basis: &MonetaryBasis,
    sources: impl IntoIterator<Item = &'a SourceEvidence>,
) -> Result<()> {
    if basis.base_date != document.base_date {
        return Err(CoreError::invalid(
            "A data-base das premissas de renda deve ser a data-base do caso.",
        ));
    }
    let evidence: BTreeSet<String> =
        document.evidence.iter().map(|item| item.id.to_string()).collect();
    if sources.into_iter().flat_map(|source| &source.evidence_ids).any(|id| !evidence.contains(id))
    {
        return Err(CoreError::invalid(
            "A fonte de uma premissa de renda cita evidência que não está neste caso.",
        ));
    }
    Ok(())
}

/// Fontes citadas pelo cronograma: fluxos, taxa de desconto e sua fundamentação de exceção.
pub(crate) fn sources(schedule: &Schedule) -> impl Iterator<Item = &SourceEvidence> {
    std::iter::once(&schedule.flows_source)
        .chain(schedule.discount_rate.iter().map(|rate| &rate.source))
        .chain(
            schedule
                .discount_rate
                .iter()
                .filter_map(|rate| rate.nonpositive_justification.as_ref()),
        )
}

/// Confere e projeta o cronograma declarado no documento.
pub fn project(document: &Document, schedule: &Schedule) -> Result<Projection> {
    bind_to_case(document, &schedule.monetary_basis, sources(schedule))?;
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
