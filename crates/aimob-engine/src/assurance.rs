//! Forma canônica e hash da árvore `assurance/` (ADR 0054).
//!
//! Difere de [`crate::canonical`] só nos números, que aqui seguem o `Number.prototype.toString` do
//! ECMAScript, a forma do RFC 8785: `5000.0` vira `5000` e `1e-09` vira `1e-9`. As duas famílias não
//! se trocam: os registros gravados são selados pela outra.
use crate::canonical::{CanonicalizationError, canonical_json_with, sha256_hex};
use serde_json::{Number, Value};

/// JSON compacto, chaves em ordem de bytes UTF-8 e números na forma do ECMAScript.
pub fn canonical_json(value: &Value) -> Result<String, CanonicalizationError> {
    canonical_json_with(value, ecmascript_number)
}

/// SHA-256 da forma canônica da árvore. Quem confere um selo remove antes o campo que o guarda.
pub fn canonical_hash(value: &Value) -> Result<String, CanonicalizationError> {
    Ok(sha256_hex(canonical_json(value)?.as_bytes()))
}

/// Todo número é lido como `f64`, inclusive o inteiro, porque é assim que o `JSON.parse` o lê.
fn ecmascript_number(number: &Number) -> Result<String, CanonicalizationError> {
    let value = number
        .as_f64()
        .filter(|value| value.is_finite())
        .ok_or(CanonicalizationError::UnsupportedNonFiniteNumber)?;
    if value == 0.0 {
        return Ok("0".into());
    }
    // `{:e}` dá os dígitos mais curtos que voltam ao mesmo f64, como o algoritmo do ECMAScript. Os
    // nomes `digits` e `point` são o `s` e o `n` de lá: o valor é 0,digits × 10^point.
    let scientific = format!("{:e}", value.abs());
    let (mantissa, exponent) =
        scientific.split_once('e').ok_or(CanonicalizationError::SerializationFailure)?;
    let exponent: i32 =
        exponent.parse().map_err(|_| CanonicalizationError::SerializationFailure)?;
    let digits = mantissa.replace('.', "");
    let point = exponent + 1;
    let body = match usize::try_from(point) {
        Ok(point @ 1..=21) if digits.len() <= point => format!("{digits:0<point$}"),
        Ok(point @ 1..=21) => format!("{}.{}", &digits[..point], &digits[point..]),
        _ if (-5..=0).contains(&point) => {
            format!("0.{}{digits}", "0".repeat(point.unsigned_abs() as usize))
        }
        _ => format!("{mantissa}e{exponent:+}"),
    };
    Ok(if value < 0.0 { format!("-{body}") } else { body })
}
