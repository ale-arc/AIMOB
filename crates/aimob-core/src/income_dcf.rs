//! Fluxo de caixa descontado mensal da renda do caso (R3, `urban-income-dcf@1.0.0`).
//!
//! O DCF desconta o cronograma de renda do próprio caso (R1) e declara só o encerramento do
//! horizonte. As premissas são parte do documento: cada alteração é uma nova revisão selada, e as
//! revisões e execuções anteriores ficam como estão. O núcleo confere a data-base do caso e as
//! evidências citadas; o motor confere as premissas e desconta. A conferência de gravação deste
//! módulo não desconta; a dos cenários da família DCF (`income_scenarios`) ainda calcula a análise.

use crate::{
    CoreError, Result,
    domain::Document,
    income_schedule::{self, Schedule, bind_to_case},
};
/// Tipos do contrato, reexportados para os adapters de transporte.
pub use aimob_engine::financial::income::dcf::{Dcf, Valuation};

/// Cronograma que o DCF desconta, com a data-base e as evidências conferidas contra o caso.
fn bound_schedule<'a>(document: &'a Document, dcf: &Dcf) -> Result<&'a Schedule> {
    let schedule = document.income_schedule.as_ref().ok_or_else(|| {
        CoreError::invalid("O DCF desconta o cronograma de renda do caso; declare-o primeiro.")
    })?;
    bind_to_case(
        document,
        &schedule.monetary_basis,
        income_schedule::sources(schedule).chain(dcf.sources()),
    )?;
    Ok(schedule)
}

/// Valida o DCF do documento, quando houver, antes de gravar a revisão. Não desconta: a recusa que
/// depende de um valor presente, como a linha que arredonda para zero, aparece em [`valuation`].
pub fn validate(document: &Document) -> Result<()> {
    let Some(dcf) = &document.income_dcf else { return Ok(()) };
    let schedule = bound_schedule(document, dcf)?;
    dcf.check(schedule).map_err(|error| CoreError::invalid(error.to_string()))
}

/// Desconta o DCF de uma revisão; recusa quando o caso não o declara.
pub fn valuation(document: &Document) -> Result<Valuation> {
    let dcf = document.income_dcf.as_ref().ok_or_else(|| {
        CoreError::invalid("Declare o encerramento do fluxo de caixa descontado.")
    })?;
    let schedule = bound_schedule(document, dcf)?;
    dcf.value(schedule).map_err(|error| CoreError::invalid(error.to_string()))
}
