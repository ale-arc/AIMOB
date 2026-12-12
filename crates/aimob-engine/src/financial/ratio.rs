//! Divisão racional inteira sob política própria (8 casas, meio para longe do zero), nunca a
//! divisão implícita do rust_decimal. Recuperada de `aimob-privado@85cf6cf5`.
use super::decimal::{Result, invalid};
use crate::EngineError;
use rust_decimal::Decimal;

/// Política de divisão declarada nos resultados de renda e de custo. O nome começa por `income`
/// porque nasceu na renda; ele já foi publicado e não muda.
pub const DIVISION_POLICY: &str = "income-rational-8@1.0.0";

const MAX: u128 = (1_u128 << 96) - 1;
pub struct Quotient {
    pub value: Decimal,
    pub display: String,
    pub exact: bool,
}
fn gcd(mut left: u128, mut right: u128) -> u128 {
    while right != 0 {
        let remainder = left % right;
        left = right;
        right = remainder;
    }
    left
}
fn decimal(mut coefficient: u128, mut scale: u32, negative: bool) -> Result<Decimal> {
    while scale > 0 && coefficient.is_multiple_of(10) {
        coefficient /= 10;
        scale -= 1;
    }
    if coefficient > MAX || scale > 28 {
        return Err(invalid("Quociente racional não representável em 96 bits/28 casas."));
    }
    let signed = coefficient as i128 * if negative { -1 } else { 1 };
    Decimal::try_from_i128_with_scale(signed, scale)
        .map_err(|_| invalid("Quociente racional não representável."))
}
fn terminating(n: u128, d: u128, exponent: i32, negative: bool) -> Option<Decimal> {
    let common = gcd(n, d);
    let n = n / common;
    let mut d = d / common;
    let mut twos = 0;
    let mut fives = 0;
    while d.is_multiple_of(2) {
        twos += 1;
        d /= 2;
    }
    while d.is_multiple_of(5) {
        fives += 1;
        d /= 5;
    }
    if d != 1 {
        return None;
    }
    let places = twos.max(fives);
    let mut coefficient = n
        .checked_mul(2_u128.checked_pow(places - twos)?)?
        .checked_mul(5_u128.checked_pow(places - fives)?)?;
    let scale = places as i32 - exponent;
    if scale < 0 {
        coefficient = coefficient.checked_mul(10_u128.checked_pow((-scale) as u32)?)?;
    }
    decimal(coefficient, scale.max(0) as u32, negative).ok()
}
fn rounded(n: u128, d: u128, exponent: i32) -> Result<u128> {
    let mut quotient = n / d;
    let mut remainder = n % d;
    let exceeds = || invalid("Intermediário da divisão racional excede os 128 bits suportados.");
    if exponent >= 0 {
        for _ in 0..exponent {
            remainder = remainder.checked_mul(10).ok_or_else(exceeds)?;
            quotient = quotient
                .checked_mul(10)
                .and_then(|q| q.checked_add(remainder / d))
                .ok_or_else(exceeds)?;
            remainder %= d;
        }
        if remainder * 2 >= d {
            quotient = quotient.checked_add(1).ok_or_else(exceeds)?;
        }
    } else {
        let divisor = 10_u128.checked_pow((-exponent) as u32).ok_or_else(exceeds)?;
        let remainder_integer = quotient % divisor;
        quotient /= divisor;
        if remainder_integer >= divisor / 2 {
            quotient = quotient.checked_add(1).ok_or_else(exceeds)?;
        }
    }
    Ok(quotient)
}
pub fn divide(numerator: Decimal, denominator: Decimal) -> Result<Quotient> {
    if denominator.is_zero() {
        return Err(EngineError::Domain(
            "Divisão por zero não é resultado indisponível igual a zero.".into(),
        ));
    }
    let numerator = numerator.normalize();
    let denominator = denominator.normalize();
    if numerator.is_zero() {
        return Ok(Quotient { value: Decimal::ZERO, display: "0.00".into(), exact: true });
    }
    let n = numerator.mantissa().unsigned_abs();
    let d = denominator.mantissa().unsigned_abs();
    let exponent = denominator.scale() as i32 - numerator.scale() as i32;
    let negative = numerator.is_sign_negative() != denominator.is_sign_negative();
    let exact = terminating(n, d, exponent, negative);
    let value = if let Some(value) = exact {
        value
    } else {
        let coefficient = rounded(n, d, exponent + 8)?;
        if coefficient == 0 {
            return Err(invalid(
                "A divisão recusa não zero racional arredondado para zero; nenhuma ausência é imputada.",
            ));
        }
        decimal(coefficient, 8, negative)?
    };
    // Display is rounded from the original rational, preventing an eight-place approximation
    // from manufacturing a half-cent tie. The original numerator/denominator remain in evidence.
    let cents = rounded(n, d, exponent + 2)?;
    let display = if cents == 0 {
        "0.00".into()
    } else {
        format!(
            "{}{whole}.{fraction:02}",
            if negative { "-" } else { "" },
            whole = cents / 100,
            fraction = cents % 100
        )
    };
    Ok(Quotient { value, display, exact: exact.is_some() })
}
