//! Capitalização direta da renda estabilizada do caso (R2, `urban-income-capitalization@1.0.0`).
//!
//! As premissas são parte do documento do caso: cada alteração é uma nova revisão selada, e as
//! revisões e execuções anteriores ficam como estão. O núcleo confere a data-base do caso e as
//! evidências citadas; o motor forma a renda e capitaliza.

use crate::{CoreError, Result, domain::Document, income_schedule::bind_to_case};
/// Tipos do contrato, reexportados para os adapters de transporte.
pub use aimob_engine::financial::income::capitalization::{Capitalization, Valuation};

/// Confere e capitaliza as premissas declaradas no documento.
pub fn capitalize(document: &Document, capitalization: &Capitalization) -> Result<Valuation> {
    bind_to_case(document, &capitalization.monetary_basis, capitalization.sources())?;
    capitalization.capitalize().map_err(|error| CoreError::invalid(error.to_string()))
}

/// Valida a capitalização do documento, quando houver, antes de gravar a revisão.
pub fn validate(document: &Document) -> Result<()> {
    document.income_capitalization.as_ref().map(|item| capitalize(document, item)).transpose()?;
    Ok(())
}

/// Capitalização de uma revisão; recusa quando o caso não a declara.
pub fn valuation(document: &Document) -> Result<Valuation> {
    let capitalization = document
        .income_capitalization
        .as_ref()
        .ok_or_else(|| CoreError::invalid("Declare as premissas da capitalização da renda."))?;
    capitalize(document, capitalization)
}
