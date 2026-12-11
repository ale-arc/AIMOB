//! Fontes, áreas e composição do custo de reprodução das benfeitorias do caso (C1,
//! `urban-cost-composition@1.0.0`).
//!
//! A composição é parte do documento do caso: cada alteração, inclusive a aplicação de uma
//! planilha importada, é uma nova revisão selada, e as revisões e execuções anteriores ficam como
//! estão. O núcleo confere o que o motor não vê: a data-base do caso e as evidências do próprio
//! caso citadas pelas declarações. O motor confere fontes, escopo e cobertura e compõe a
//! reprodução, sem terreno e sem habilitar adoção.

use crate::{CoreError, Result, domain::Document};
/// Tipos do contrato, reexportados para os adapters de transporte.
pub use aimob_engine::financial::cost::{Composition, Reproduction};
use std::collections::BTreeSet;

/// Confere e compõe a reprodução declarada no documento.
pub fn reproduce(document: &Document, composition: &Composition) -> Result<Reproduction> {
    if composition.base_date != document.base_date {
        return Err(CoreError::invalid(
            "A data-base da composição do custo deve ser a data-base do caso.",
        ));
    }
    check_evidence(document, composition.evidence_ids())?;
    composition.reproduce().map_err(|error| CoreError::invalid(error.to_string()))
}

/// Recusa a declaração do custo que cita evidência de fora do caso.
pub(crate) fn check_evidence<'a>(
    document: &Document,
    mut ids: impl Iterator<Item = &'a String>,
) -> Result<()> {
    let evidence: BTreeSet<String> =
        document.evidence.iter().map(|item| item.id.to_string()).collect();
    if ids.any(|id| !evidence.contains(id)) {
        return Err(CoreError::invalid(
            "Uma declaração do custo cita evidência que não está neste caso.",
        ));
    }
    Ok(())
}

/// Valida a composição do documento, quando houver, antes de gravar a revisão.
pub fn validate(document: &Document) -> Result<()> {
    document.cost_composition.as_ref().map(|item| reproduce(document, item)).transpose()?;
    Ok(())
}

/// Reprodução de uma revisão; recusa quando o caso não declara composição do custo.
pub fn reproduction(document: &Document) -> Result<Reproduction> {
    let composition = document
        .cost_composition
        .as_ref()
        .ok_or_else(|| CoreError::invalid("Declare as fontes e a composição do custo."))?;
    reproduce(document, composition)
}
