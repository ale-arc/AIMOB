//! Método involutivo com aquisição linear do terreno (R4, `urban-involutive@1.0.0`).
//!
//! O aproveitamento hipotético, a absorção, os desembolsos, o residual e os encargos de aquisição
//! são parte do documento: cada alteração é uma nova revisão selada, e as revisões e execuções
//! anteriores ficam como estão. O núcleo confere a data-base do caso e as evidências citadas; o
//! motor confere as premissas e resolve a equação do terreno. A gravação só confere; quem resolve
//! é a consulta.

use crate::{CoreError, Result, domain::Document, income_schedule::bind_to_case};
/// Tipos do contrato, reexportados para os adapters de transporte.
pub use aimob_engine::financial::income::involutive::{Involutive, Residual, Valuation};

/// Involutivo declarado no caso, quando houver, com a data-base e as evidências conferidas.
fn bound_involutive(document: &Document) -> Result<Option<&Involutive>> {
    let Some(involutive) = &document.involutive else { return Ok(None) };
    bind_to_case(document, &involutive.monetary_basis, involutive.sources())?;
    Ok(Some(involutive))
}

/// Valida o involutivo do documento, quando houver, antes de gravar a revisão. Não desconta: a
/// recusa que depende de um valor presente aparece em [`valuation`].
pub fn validate(document: &Document) -> Result<()> {
    let Some(involutive) = bound_involutive(document)? else { return Ok(()) };
    involutive.check().map_err(|error| CoreError::invalid(error.to_string()))
}

/// Involutivo de uma revisão; recusa quando o caso não o declara.
pub fn valuation(document: &Document) -> Result<Valuation> {
    let involutive = bound_involutive(document)?
        .ok_or_else(|| CoreError::invalid("Declare o aproveitamento hipotético do involutivo."))?;
    involutive.value().map_err(|error| CoreError::invalid(error.to_string()))
}
