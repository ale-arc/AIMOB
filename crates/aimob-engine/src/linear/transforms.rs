//! Supported transformations and Jacobian sums for linear models.
//!
//! Follows Box & Cox transformation standards and parity with Python/TypeScript.

pub const SUPPORTED_TRANSFORMS: &[&str] =
    &["identity", "log", "log10", "inverse", "square", "sqrt", "inverse_square", "inverse_sqrt"];

/// Transformations that reverse the direction of an effect, read on positive values: a
/// coefficient on g(x) has the opposite sign of the effect of x on the original scale.
pub fn is_decreasing(kind: &str) -> bool {
    matches!(kind, "inverse" | "inverse_square" | "inverse_sqrt")
}

const LOG_TWO: f64 = std::f64::consts::LN_2;

fn log_of_log_ten() -> f64 {
    10.0_f64.ln().ln()
}

pub fn is_supported_transform(kind: &str) -> bool {
    SUPPORTED_TRANSFORMS.contains(&kind)
}

pub fn apply_transform(values: &[f64], kind: &str) -> Result<Vec<f64>, String> {
    if values.iter().any(|value| !value.is_finite()) {
        return Err("Valores da transformação devem ser finitos.".into());
    }
    let result = match kind {
        "identity" => Ok(values.to_vec()),
        "log" => {
            if values.iter().any(|&v| v <= 0.0) {
                return Err("Transformações logarítmicas exigem valores estritamente positivos."
                    .to_string());
            }
            Ok(values.iter().map(|&v| v.ln()).collect())
        }
        "log10" => {
            if values.iter().any(|&v| v <= 0.0) {
                return Err("Transformações logarítmicas exigem valores estritamente positivos."
                    .to_string());
            }
            Ok(values.iter().map(|&v| v.log10()).collect())
        }
        "inverse" => {
            if values.contains(&0.0) {
                return Err("A transformação inversa não admite zero.".to_string());
            }
            Ok(values.iter().map(|&v| 1.0 / v).collect())
        }
        "square" => Ok(values.iter().map(|&v| v * v).collect()),
        "sqrt" => {
            if values.iter().any(|&v| v < 0.0) {
                return Err("A raiz quadrada não admite valores negativos.".to_string());
            }
            Ok(values.iter().map(|&v| v.sqrt()).collect())
        }
        "inverse_square" => {
            if values.contains(&0.0) {
                return Err("A transformação 1/x² não admite zero.".to_string());
            }
            Ok(values.iter().map(|&v| 1.0 / (v * v)).collect())
        }
        "inverse_sqrt" => {
            if values.iter().any(|&v| v <= 0.0) {
                return Err(
                    "A transformação 1/√x exige valores estritamente positivos.".to_string()
                );
            }
            Ok(values.iter().map(|&v| 1.0 / v.sqrt()).collect())
        }
        _ => Err(format!("Transformação não suportada: {kind}.")),
    };
    finite(result)
}

pub fn invert_transform(values: &[f64], kind: &str) -> Result<Vec<f64>, String> {
    invert_on_branch(values, kind, None)
}

/// Branch of a non-injective inverse, identified by the sign of the observed Y sample.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InverseBranch {
    Positive,
    Negative,
}

pub fn invert_on_branch(
    values: &[f64],
    kind: &str,
    branch: Option<InverseBranch>,
) -> Result<Vec<f64>, String> {
    if values.iter().any(|value| !value.is_finite()) {
        return Err("Valores da inversão devem ser finitos.".into());
    }
    let result = match kind {
        "identity" => Ok(values.to_vec()),
        "log" => Ok(values.iter().map(|&v| v.exp()).collect()),
        "log10" => Ok(values.iter().map(|&v| 10.0_f64.powf(v)).collect()),
        "inverse" => {
            if values.contains(&0.0) {
                return Err(
                    "A transformação inversa não pode retornar a partir de zero.".to_string()
                );
            }
            Ok(values.iter().map(|&v| 1.0 / v).collect())
        }
        "square" => {
            if values.iter().any(|&v| v < 0.0) {
                return Err(
                    "A raiz da predição quadrática exige valores não negativos.".to_string()
                );
            }
            Ok(values
                .iter()
                .map(
                    |&v| if branch == Some(InverseBranch::Negative) { -v.sqrt() } else { v.sqrt() },
                )
                .collect())
        }
        "sqrt" => Ok(values.iter().map(|&v| v * v).collect()),
        "inverse_square" | "inverse_sqrt" => {
            // Both images are strictly positive: a non-positive prediction has no preimage.
            if values.iter().any(|&v| v <= 0.0) {
                return Err(format!(
                    "A inversa de {} exige predição estritamente positiva.",
                    if kind == "inverse_square" { "1/x²" } else { "1/√x" }
                ));
            }
            Ok(values
                .iter()
                .map(|&v| {
                    if kind == "inverse_sqrt" {
                        1.0 / (v * v)
                    } else if branch == Some(InverseBranch::Negative) {
                        -1.0 / v.sqrt()
                    } else {
                        1.0 / v.sqrt()
                    }
                })
                .collect())
        }
        _ => Err(format!("Transformação não suportada: {kind}.")),
    };
    finite(result)
}

/// Inverting endpoints is valid only when the whole interval stays on one branch.
pub fn invert_interval(
    lower: f64,
    upper: f64,
    kind: &str,
    branch: Option<InverseBranch>,
) -> Result<(f64, f64), String> {
    if !lower.is_finite() || !upper.is_finite() || lower > upper {
        return Err("Intervalo transformado inválido.".into());
    }
    if (kind == "inverse" && lower <= 0.0 && upper >= 0.0)
        || (matches!(kind, "square" | "sqrt") && lower < 0.0)
        || (matches!(kind, "inverse_square" | "inverse_sqrt") && lower <= 0.0)
    {
        return Err("Intervalo cruza descontinuidade ou domínio inválido da inversão.".into());
    }
    let values = invert_on_branch(&[lower, upper], kind, branch)?;
    Ok((values[0].min(values[1]), values[0].max(values[1])))
}

/// g'(x), with explicit numerical unavailability instead of a fabricated zero.
pub fn transform_derivative(x: f64, kind: &str) -> Result<f64, String> {
    apply_transform(&[x], kind)?;
    let derivative = match kind {
        "identity" => 1.0,
        "log" => 1.0 / x,
        "log10" => 1.0 / (std::f64::consts::LN_10 * x),
        "inverse" => -1.0 / x.powi(2),
        "square" => 2.0 * x,
        "sqrt" => 1.0 / (2.0 * x.sqrt()),
        "inverse_square" => -2.0 / x.powi(3),
        "inverse_sqrt" => -0.5 / (x * x.sqrt()),
        _ => return Err(format!("Transformação não suportada: {kind}.")),
    };
    if derivative.is_finite() && (derivative != 0.0 || kind == "square" && x == 0.0) {
        Ok(derivative)
    } else {
        Err("Derivada fora da resolução numérica ou singular.".into())
    }
}

pub fn inverse_derivative(
    z: f64,
    kind: &str,
    branch: Option<InverseBranch>,
) -> Result<f64, String> {
    let y = invert_on_branch(&[z], kind, branch)?[0];
    // Preserve the existing sqrt inverse derivative, including its historical z sign.
    let derivative = if kind == "sqrt" { 2.0 * z } else { 1.0 / transform_derivative(y, kind)? };
    if derivative.is_finite() && derivative != 0.0 {
        Ok(derivative)
    } else {
        Err("Derivada da inversão fora da resolução numérica ou singular.".into())
    }
}

fn finite(result: Result<Vec<f64>, String>) -> Result<Vec<f64>, String> {
    result.and_then(|values| {
        if values.iter().all(|value| value.is_finite()) {
            Ok(values)
        } else {
            Err("A transformação excedeu a resolução numérica.".into())
        }
    })
}

pub fn log_jacobian_sum(values: &[f64], kind: &str) -> Result<f64, String> {
    if kind == "identity" {
        return Ok(0.0);
    }
    if !is_supported_transform(kind) {
        return Err(format!("Transformação não suportada: {kind}."));
    }

    if matches!(kind, "log" | "log10" | "sqrt" | "inverse_sqrt") {
        if values.iter().any(|&v| v <= 0.0) {
            return Err(format!("O jacobiano de '{kind}' exige valores estritamente positivos."));
        }
    } else {
        let has_zero = values.contains(&0.0);
        let has_pos = values.iter().any(|&v| v > 0.0);
        let has_neg = values.iter().any(|&v| v < 0.0);
        if has_zero || (has_pos && has_neg) {
            return Err(format!(
                "O jacobiano de '{kind}' exige uma amostra de sinal único e sem zero, onde a transformação é monótona."
            ));
        }
    }

    let count = values.len() as f64;
    let log_absolute_sum: f64 = values.iter().map(|&v| v.abs().ln()).sum();

    match kind {
        "log" => Ok(-log_absolute_sum),
        "log10" => Ok(-log_absolute_sum - count * log_of_log_ten()),
        "inverse" => Ok(-2.0 * log_absolute_sum),
        "square" => Ok(count * LOG_TWO + log_absolute_sum),
        "sqrt" => Ok(-count * LOG_TWO - 0.5 * log_absolute_sum),
        // log|−2/y³| and log|−1/(2·y^{3/2})|.
        "inverse_square" => Ok(count * LOG_TWO - 3.0 * log_absolute_sum),
        "inverse_sqrt" => Ok(-count * LOG_TWO - 1.5 * log_absolute_sum),
        _ => Err(format!("Transformação não suportada: {kind}.")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_transforms_forward_inverse() {
        let original = vec![1.0, 2.0, 4.0, 10.0];
        for &kind in SUPPORTED_TRANSFORMS {
            let transformed = apply_transform(&original, kind).unwrap();
            let inverted = invert_transform(&transformed, kind).unwrap();
            for (orig, inv) in original.iter().zip(inverted.iter()) {
                assert!((orig - inv).abs() < 1e-10, "kind: {kind}");
            }
        }
    }

    #[test]
    fn test_log_jacobian_sum() {
        let values = vec![2.0, 4.0, 8.0];
        assert_eq!(log_jacobian_sum(&values, "identity").unwrap(), 0.0);
        assert!(log_jacobian_sum(&values, "log").is_ok());
        assert!(log_jacobian_sum(&values, "inverse").is_ok());
        assert!(log_jacobian_sum(&values, "square").is_ok());
        assert!(log_jacobian_sum(&values, "sqrt").is_ok());
    }

    #[test]
    fn test_domain_rejections() {
        assert!(apply_transform(&[0.0, 1.0], "log").is_err());
        assert!(apply_transform(&[0.0, 1.0], "inverse").is_err());
        assert!(apply_transform(&[-1.0, 1.0], "sqrt").is_err());
    }
}
