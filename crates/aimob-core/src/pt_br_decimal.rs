//! Leitura inequívoca de números escritos em pt-BR: vírgula decimal e ponto só como separador
//! de milhar, em grupos de três. Ponto fora desse papel é ambíguo e é recusado, nunca
//! reinterpretado em silêncio ("6.500" é seis mil e quinhentos, não 6,5).

/// Orientação mostrada a quem digitou uma forma recusada.
pub const HOW_TO_WRITE: &str = "Use vírgula para decimais e ponto só para milhar, em grupos de três (ex.: 6.500,25 ou 6500,25).";

/// Converte o texto pt-BR em decimal canônico com ponto, sem separador de milhar.
pub fn canonical(text: &str) -> Result<String, String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err("Valor numérico vazio.".into());
    }
    let (sign, body) = trimmed.strip_prefix('-').map_or(("", trimmed), |rest| ("-", rest));
    let (whole, fraction) = match body.split_once(',') {
        Some((whole, fraction)) => (whole, Some(fraction)),
        None => (body, None),
    };
    let digits = |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
    let whole_ok = if whole.contains('.') {
        let mut groups = whole.split('.');
        let head = groups.next().unwrap_or_default();
        digits(head) && head.len() <= 3 && groups.all(|group| digits(group) && group.len() == 3)
    } else {
        digits(whole)
    };
    if !whole_ok || fraction.is_some_and(|fraction| !digits(fraction)) {
        return Err(format!("Valor numérico inválido ou ambíguo: \"{trimmed}\". {HOW_TO_WRITE}"));
    }
    let whole = whole.replace('.', "");
    Ok(match fraction {
        Some(fraction) => format!("{sign}{whole}.{fraction}"),
        None => format!("{sign}{whole}"),
    })
}

/// Lê o texto pt-BR como número finito.
pub fn number(text: &str) -> Result<f64, String> {
    canonical(text)?
        .parse::<f64>()
        .ok()
        .filter(|value| value.is_finite())
        .ok_or_else(|| format!("Valor numérico inválido: \"{}\".", text.trim()))
}

/// Escreve um número finito na forma pt-BR que [`number`] lê de volta: vírgula decimal, sem
/// separador de milhar e sem expoente (o `Display` de `f64` nunca usa notação científica).
pub fn write(value: f64) -> Option<String> {
    if !value.is_finite() {
        return None;
    }
    let value = if value == 0.0 { 0.0 } else { value };
    Some(value.to_string().replace('.', ","))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_unambiguous_pt_br_forms() {
        for (text, expected) in [
            ("6.500", "6500"),
            ("6.500,25", "6500.25"),
            ("1.234.567", "1234567"),
            ("6500,5", "6500.5"),
            ("6500", "6500"),
            (" 72,5 ", "72.5"),
            ("0,00000001", "0.00000001"),
            ("-3,5", "-3.5"),
        ] {
            assert_eq!(canonical(text).as_deref(), Ok(expected), "{text}");
        }
    }

    #[test]
    fn refuses_ambiguous_forms_saying_how_to_write() {
        for text in ["6.5", "6.50", "6,500.00", "6500.25", "1.2345", "12345.678", "", "  ", ",5"] {
            let error = canonical(text).expect_err(text);
            assert!(error.contains("vírgula") || error.contains("vazio"), "{text}: {error}");
        }
        for text in ["abc", "6,5,0", "1e5", "6.500,", "--1"] {
            assert!(canonical(text).is_err(), "{text}");
        }
    }

    #[test]
    fn number_reads_the_canonical_form() {
        assert_eq!(number("6.500"), Ok(6500.0));
        assert_eq!(number("6.500,25"), Ok(6500.25));
    }

    #[test]
    fn write_never_uses_exponent_and_reads_back() {
        for (value, expected) in [
            (6500.25, "6500,25"),
            (1050.5, "1050,5"),
            (1e-7, "0,0000001"),
            (1e21, "1000000000000000000000"),
            (-2.5e-8, "-0,000000025"),
            (-0.0, "0"),
        ] {
            let text = write(value).expect("finito");
            assert_eq!(text, expected);
            assert_eq!(number(&text), Ok(value), "{text}");
        }
        assert_eq!(write(f64::NAN), None);
        assert_eq!(write(f64::INFINITY), None);
    }
}
