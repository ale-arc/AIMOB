//! Escrita de números para o laudo em pt-BR: vírgula decimal e ponto de milhar em grupos de
//! três, a forma que `pt_br_decimal::canonical` lê de volta.

/// Escreve um decimal canônico (ponto decimal, sem milhar) com separador de milhar.
pub fn grouped(canonical: &str) -> String {
    let (sign, body) = canonical.strip_prefix('-').map_or(("", canonical), |rest| ("-", rest));
    let (whole, fraction) = body.split_once('.').map_or((body, None), |(w, f)| (w, Some(f)));
    let mut out = String::new();
    for (index, digit) in whole.chars().enumerate() {
        if index > 0 && (whole.len() - index) % 3 == 0 {
            out.push('.');
        }
        out.push(digit);
    }
    match fraction {
        Some(fraction) => format!("{sign}{out},{fraction}"),
        None => format!("{sign}{out}"),
    }
}

/// Escreve um número do motor com casas fixas.
pub fn fixed(value: f64, decimals: usize) -> String {
    grouped(&format!("{value:.decimals$}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pt_br_decimal::canonical;

    #[test]
    fn escreve_o_que_o_leitor_pt_br_le_de_volta() {
        for (canonical_text, written) in [
            ("6500.25", "6.500,25"),
            ("1234567", "1.234.567"),
            ("-123", "-123"),
            ("-1234.5", "-1.234,5"),
            ("0.00000001", "0,00000001"),
            ("999", "999"),
        ] {
            assert_eq!(grouped(canonical_text), written);
            assert_eq!(canonical(written).as_deref(), Ok(canonical_text));
        }
        assert_eq!(fixed(1234.5678, 2), "1.234,57");
        assert_eq!(fixed(-0.25, 4), "-0,2500");
    }
}
