//! Método involutivo com aquisição linear do terreno (R4, `urban-involutive@1.0.0`).
//!
//! O aproveitamento hipotético, a absorção, os desembolsos, o residual e os encargos de aquisição
//! são parte do documento: cada alteração é uma nova revisão selada, e as revisões e execuções
//! anteriores ficam como estão. O núcleo confere a data-base do caso e as evidências citadas; o
//! motor resolve a equação do terreno.

use crate::{CoreError, Result, domain::Document, income_schedule::bind_to_case};
/// Tipos do contrato, reexportados para os adapters de transporte.
pub use aimob_engine::financial::income::involutive::{Involutive, Residual, Valuation};

/// Confere e resolve o involutivo declarado.
pub fn value(document: &Document, involutive: &Involutive) -> Result<Valuation> {
    bind_to_case(document, &involutive.monetary_basis, involutive.sources())?;
    involutive.value().map_err(|error| CoreError::invalid(error.to_string()))
}

/// Valida o involutivo do documento, quando houver, antes de gravar a revisão.
pub fn validate(document: &Document) -> Result<()> {
    document.involutive.as_ref().map(|involutive| value(document, involutive)).transpose()?;
    Ok(())
}

/// Involutivo de uma revisão; recusa quando o caso não o declara.
pub fn valuation(document: &Document) -> Result<Valuation> {
    let involutive = document
        .involutive
        .as_ref()
        .ok_or_else(|| CoreError::invalid("Declare o aproveitamento hipotético do involutivo."))?;
    value(document, involutive)
}
