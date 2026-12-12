//! Exact terminating decimal arithmetic; display rounding never replaces authoritative values.
use crate::EngineError;
use rust_decimal::{Decimal, RoundingStrategy};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub type Result<T> = std::result::Result<T, EngineError>;
const MAX_SCALE: u32 = 28;
const MAX_MANTISSA: u128 = (1_u128 << 96) - 1;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Contract {
    pub version: String,
    pub sha256: String,
}

pub fn contract() -> Contract {
    let policy: Value =
        serde_json::from_str(include_str!("../../../../protocols/financial-decimal/1.0.0.json"))
            .expect("bundled decimal arithmetic policy");
    Contract {
        version: "1.0.0".into(),
        sha256: crate::canonical::canonical_hash(&policy)
            .expect("finite decimal arithmetic policy"),
    }
}

pub(super) fn invalid(message: &str) -> EngineError {
    EngineError::Domain(message.into())
}

/// Plain decimal text only. Harmless fractional zeros are removed before storage checks.
pub fn parse(text: &str) -> Result<Decimal> {
    let unsigned = text.strip_prefix('-').unwrap_or(text);
    let (whole, fraction) = unsigned.split_once('.').unwrap_or((unsigned, ""));
    if whole.is_empty()
        || !whole.bytes().all(|byte| byte.is_ascii_digit())
        || (whole.len() > 1 && whole.starts_with('0'))
        || !fraction.bytes().all(|byte| byte.is_ascii_digit())
        || (unsigned.contains('.') && fraction.is_empty())
        || fraction.len() > MAX_SCALE as usize
    {
        return Err(invalid(
            "Decimal exige string canônica simples, sem expoente, agrupamento ou mais de 28 casas.",
        ));
    }
    let fraction = fraction.trim_end_matches('0');
    let digits = format!("{whole}{fraction}");
    let magnitude: u128 =
        digits.parse().map_err(|_| invalid("Mantissa decimal excede o domínio de 96 bits."))?;
    if magnitude > MAX_MANTISSA {
        return Err(invalid("Mantissa decimal excede o domínio de 96 bits."));
    }
    let mantissa = magnitude as i128 * if text.starts_with('-') { -1 } else { 1 };
    exact(mantissa, fraction.len() as u32)
}

fn exact(mut mantissa: i128, mut scale: u32) -> Result<Decimal> {
    if mantissa == 0 {
        return Ok(Decimal::ZERO);
    }
    while scale > 0 && mantissa % 10 == 0 {
        mantissa /= 10;
        scale -= 1;
    }
    if scale > MAX_SCALE || mantissa.unsigned_abs() > MAX_MANTISSA {
        return Err(invalid(
            "Resultado decimal exato não representável em 96 bits/28 casas; nenhuma quantização ou zero imputado.",
        ));
    }
    Decimal::try_from_i128_with_scale(mantissa, scale)
        .map_err(|_| invalid("Resultado decimal exato não representável."))
}

fn parts(value: Decimal) -> (i128, u32) {
    let normalized = value.normalize();
    (normalized.mantissa(), normalized.scale())
}

fn align(value: i128, shift: u32) -> Result<i128> {
    value
        .checked_mul(10_i128.pow(shift))
        .ok_or_else(|| invalid("Intermediário decimal exato excede os 128 bits suportados."))
}

fn sum(left: Decimal, right: Decimal, subtract: bool) -> Result<Decimal> {
    let (left, left_scale) = parts(left);
    let (right, right_scale) = parts(right);
    let scale = left_scale.max(right_scale);
    let left = align(left, scale - left_scale)?;
    let right = align(right, scale - right_scale)?;
    let total = if subtract { left.checked_sub(right) } else { left.checked_add(right) }
        .ok_or_else(|| invalid("Soma decimal exata excede os 128 bits suportados."))?;
    exact(total, scale)
}

pub fn add(left: Decimal, right: Decimal) -> Result<Decimal> {
    sum(left, right, false)
}

pub fn sub(left: Decimal, right: Decimal) -> Result<Decimal> {
    sum(left, right, true)
}

pub fn mul(left: Decimal, right: Decimal) -> Result<Decimal> {
    let (mut left, left_scale) = parts(left);
    let (mut right, right_scale) = parts(right);
    let mut scale = left_scale + right_scale;
    if left == 0 || right == 0 {
        return Ok(Decimal::ZERO);
    }
    // Cancel decimal factors across operands before multiplication can overflow.
    while scale > 0 {
        if left % 2 == 0 && right % 5 == 0 {
            left /= 2;
            right /= 5;
        } else if left % 5 == 0 && right % 2 == 0 {
            left /= 5;
            right /= 2;
        } else {
            break;
        }
        scale -= 1;
    }
    let product = left
        .checked_mul(right)
        .ok_or_else(|| invalid("Produto decimal exato excede os 128 bits suportados."))?;
    exact(product, scale)
}

/// Explicit final two-place presentation; never use the returned text to classify a result.
pub fn money2(value: Decimal) -> Result<String> {
    let rounded = value.round_dp_with_strategy(2, RoundingStrategy::MidpointAwayFromZero);
    if rounded.is_zero() {
        return Ok("0.00".into());
    }
    let text = rounded.normalize().to_string();
    let (whole, fraction) = text.split_once('.').unwrap_or((&text, ""));
    match fraction.len() {
        0 => Ok(format!("{whole}.00")),
        1 => Ok(format!("{whole}.{fraction}0")),
        2 => Ok(text),
        _ => Err(invalid("Arredondamento monetário não produziu duas casas explícitas.")),
    }
}
