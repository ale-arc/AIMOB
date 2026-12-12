//! Forma canônica e hash da árvore `assurance/` (ADR 0054).
//!
//! Difere de [`crate::canonical`] só nos números, que aqui seguem o `Number.prototype.toString` do
//! ECMAScript, a forma do RFC 8785: `5000.0` vira `5000` e `1e-09` vira `1e-9`. As duas famílias não
//! se trocam: os registros gravados são selados pela outra.
use crate::canonical::{CanonicalizationError, canonical_json_with, sha256_hex};
use serde_json::{Number, Value};
use std::sync::LazyLock;

/// Manifesto embutido no binário: o registro de quais documentos da árvore o motor aceita. Quem o
/// confere contra os arquivos são os testes dos dois runtimes (`assurance/README.md`).
static MANIFEST: LazyLock<Value> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../assurance/manifest.json"))
        .expect("manifesto de assurance")
});

/// Hash registrado no manifesto para a entrada `<documento>@<versão>`; `None` se ela não existe.
pub(crate) fn registered_hash(entry: &str) -> Option<&'static str> {
    MANIFEST["entries"][entry]["documentHash"].as_str()
}

/// JSON compacto, chaves em ordem de bytes UTF-8 e números na forma do ECMAScript.
pub fn assurance_json(value: &Value) -> Result<String, CanonicalizationError> {
    canonical_json_with(value, ecmascript_number)
}

/// SHA-256 da forma canônica da árvore. Quem confere um selo remove antes o campo que o guarda.
pub fn assurance_hash(value: &Value) -> Result<String, CanonicalizationError> {
    Ok(sha256_hex(assurance_json(value)?.as_bytes()))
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
    let (digits, point) = shortest_digits(value.abs())?;
    let body = match usize::try_from(point) {
        Ok(point @ 1..=21) if digits.len() <= point => format!("{digits:0<point$}"),
        Ok(point @ 1..=21) => format!("{}.{}", &digits[..point], &digits[point..]),
        _ if (-5..=0).contains(&point) => {
            format!("0.{}{digits}", "0".repeat(point.unsigned_abs() as usize))
        }
        _ => {
            let (first, rest) = digits.split_at(1);
            let dot = if rest.is_empty() { "" } else { "." };
            format!("{first}{dot}{rest}e{:+}", point - 1)
        }
    };
    Ok(if value < 0.0 { format!("-{body}") } else { body })
}

/// Os dígitos mais curtos que voltam ao mesmo `f64` positivo e a posição da vírgula: o valor é
/// 0,dígitos × 10^posição. Vêm do serde, que no empate entre dois candidatos fica com o dígito par,
/// como o ECMAScript. O `{:e}` do Rust arredonda o empate para cima (`1000000000000000.3`, não `.2`).
fn shortest_digits(value: f64) -> Result<(String, i32), CanonicalizationError> {
    let failure = || CanonicalizationError::SerializationFailure;
    let text = Number::from_f64(value).ok_or_else(failure)?.to_string();
    let (mantissa, exponent) = text.split_once('e').unwrap_or((&text, "0"));
    let (integer, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let exponent: i32 = exponent.parse().map_err(|_| failure())?;
    let all = format!("{integer}{fraction}");
    let significant = all.trim_start_matches('0');
    let offset = integer.len() as i32 - (all.len() - significant.len()) as i32;
    Ok((significant.trim_end_matches('0').to_owned(), offset + exponent))
}
