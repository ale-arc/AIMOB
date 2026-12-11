//! Fluxo de caixa descontado mensal da renda do caso (R3, `urban-income-dcf@1.0.0`).
//!
//! O DCF desconta o cronograma de renda do próprio caso (R1) e declara só o encerramento do
//! horizonte. As premissas são parte do documento: cada alteração é uma nova revisão selada, e as
//! revisões e execuções anteriores ficam como estão. O núcleo confere a data-base do caso e as
//! evidências citadas; o motor desconta.

use crate::{
    CoreError, Result,
    domain::Document,
    income_schedule::{self, bind_to_case},
};
/// Tipos do contrato, reexportados para os adapters de transporte.
pub use aimob_engine::financial::income::dcf::{Dcf, Valuation};

/// Confere e desconta o cronograma do documento com o encerramento declarado.
pub fn value(document: &Document, dcf: &Dcf) -> Result<Valuation> {
    let schedule = document.income_schedule.as_ref().ok_or_else(|| {
        CoreError::invalid("O DCF desconta o cronograma de renda do caso; declare-o primeiro.")
    })?;
    bind_to_case(
        document,
        &schedule.monetary_basis,
        income_schedule::sources(schedule).chain(dcf.sources()),
    )?;
    dcf.value(schedule).map_err(|error| CoreError::invalid(error.to_string()))
}

/// Valida o DCF do documento, quando houver, antes de gravar a revisão.
pub fn validate(document: &Document) -> Result<()> {
    document.income_dcf.as_ref().map(|dcf| value(document, dcf)).transpose()?;
    Ok(())
}

/// DCF de uma revisão; recusa quando o caso não o declara.
pub fn valuation(document: &Document) -> Result<Valuation> {
    let dcf = document.income_dcf.as_ref().ok_or_else(|| {
        CoreError::invalid("Declare o encerramento do fluxo de caixa descontado.")
    })?;
    value(document, dcf)
}
