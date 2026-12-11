//! Read-only candidate magnitudes of a sealed IC80 execution in its frozen reference (F5, #707).
//!
//! The origin is the one the documentary plan verified for the same execution; the conversion
//! is never stored, never recomputes the interval and never becomes an adoption basis.
use crate::{CoreError, Result, factor_documentary_framing, models::FrozenCalculation};
use aimob_engine::factors::value_conversion;
use serde_json::Value;

/// Projects the conversion over the verified origin of the sealed execution.
pub fn project(frozen: &FrozenCalculation) -> Result<Value> {
    let source = factor_documentary_framing::project(frozen)?["source"].take();
    let subject = source["subjectId"]
        .as_str()
        .ok_or_else(|| CoreError::invalid("Conversão sem avaliando de origem."))?;
    let evidence = frozen
        .recognized
        .factor_document_evidence(subject)
        .map_err(|error| CoreError::invalid(error.to_string()))?;
    value_conversion::project(&evidence, source.clone())
        .map_err(|error| CoreError::invalid(error.to_string()))
}
