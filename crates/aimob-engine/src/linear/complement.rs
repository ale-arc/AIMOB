//! Diagnóstico complementar da regressão (#725): normalidade por faixas, correlações
//! isoladas e parciais na escala transformada e ajuste descritivo na escala de Y.
//!
//! Nenhuma grandeza deste módulo alimenta o grau, a compliance ou o enquadramento: são
//! leituras para o avaliador registrar a análise dos pressupostos (NBR 14653-2:2011
//! A.2.1.2 c e A.2.1.5.2).

use super::math::{clean_8, invert_matrix};
use super::policy::absolute_at_most;
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// Faixas de resíduo padronizado e o percentual da normal que a norma lhes associa.
const NORMALITY_BANDS: [(f64, f64); 3] = [(1.0, 68.0), (1.64, 90.0), (1.96, 95.0)];
/// Limiar de |r| entre independentes que a A.2.1.5.2 manda examinar.
const HIGH_CORRELATION: f64 = 0.80;

pub(crate) type Matrix = BTreeMap<String, BTreeMap<String, Option<f64>>>;

/// Grandezas do ajuste já calculadas pelo motor, na escala transformada e na de Y.
pub(crate) struct ComplementInput<'a> {
    pub dependent: &'a str,
    pub independents: &'a [String],
    /// Y e regressoras na escala transformada; as regressoras na ordem de `independents`.
    pub dependent_transformed: &'a [f64],
    pub independents_transformed: &'a [Vec<f64>],
    pub residuals_transformed: &'a [f64],
    pub observed_original: &'a [f64],
    pub fitted_original: &'a [f64],
    pub residual_standard_error: f64,
    pub degrees_of_freedom: f64,
    pub has_residual_variance: bool,
}

/// Resultado do diagnóstico: o bloco publicado e a matriz de correlações parciais.
pub(crate) struct Complement {
    pub block: Value,
    pub partial_correlation_matrix: Matrix,
}

pub(crate) fn describe(input: &ComplementInput) -> Complement {
    let names: Vec<String> = std::iter::once(input.dependent.to_string())
        .chain(input.independents.iter().cloned())
        .collect();
    let columns: Vec<&[f64]> = std::iter::once(input.dependent_transformed)
        .chain(input.independents_transformed.iter().map(Vec::as_slice))
        .collect();
    let isolated = isolated_correlations(&columns);
    let partial = input.has_residual_variance.then(|| partial_correlations(&isolated)).flatten();
    let partial_reason = if !input.has_residual_variance {
        Some("Variância residual nula: as correlações parciais ficam indefinidas.")
    } else if partial.is_none() {
        Some("Matriz de correlações singular: as correlações parciais ficam indefinidas.")
    } else {
        None
    };
    let block = json!({
        "normality_bands": normality_bands(input),
        "correlations": {
            "scale": "transformed",
            "variables": names,
            "isolated": as_matrix(&names, &isolated),
            "high_threshold": HIGH_CORRELATION,
            "high_pairs": high_pairs(input.independents, &isolated),
            "partial_unavailable_reason": partial_reason,
        },
        "estimate_scale_fit": estimate_scale_fit(input),
    });
    Complement {
        block,
        partial_correlation_matrix: partial
            .map(|matrix| as_matrix(&names, &matrix))
            .unwrap_or_default(),
    }
}

/// Resíduo padronizado = resíduo transformado ÷ desvio-padrão da regressão. O valor no limite
/// da faixa está dentro dela, pela regra de empate da ADR 0053.
fn normality_bands(input: &ComplementInput) -> Value {
    let total = input.residuals_transformed.len();
    let available = input.has_residual_variance
        && input.residual_standard_error.is_finite()
        && input.residual_standard_error > 0.0;
    let bands: Vec<Value> = NORMALITY_BANDS
        .iter()
        .map(|&(limit, theoretical)| {
            let count = available.then(|| {
                input
                    .residuals_transformed
                    .iter()
                    .filter(|&&e| absolute_at_most(e / input.residual_standard_error, limit))
                    .count()
            });
            json!({
                "limit": limit,
                "count": count,
                "observed_percent": count.map(|c| clean_8(100.0 * c as f64 / total as f64)),
                "theoretical_percent": theoretical,
            })
        })
        .collect();
    json!({
        "available": available,
        "unavailable_reason": (!available)
            .then_some("Variância residual nula: os resíduos padronizados ficam indefinidos."),
        "total": total,
        "bands": bands,
    })
}

/// Correlação de Pearson entre cada par de colunas; `None` quando uma delas é constante.
fn isolated_correlations(columns: &[&[f64]]) -> Vec<Vec<Option<f64>>> {
    let centered: Vec<(Vec<f64>, f64)> = columns
        .iter()
        .map(|column| {
            let mean = column.iter().sum::<f64>() / column.len() as f64;
            let deviations: Vec<f64> = column.iter().map(|v| v - mean).collect();
            let norm = deviations.iter().map(|d| d * d).sum::<f64>().sqrt();
            (deviations, norm)
        })
        .collect();
    centered
        .iter()
        .map(|(a, norm_a)| {
            centered
                .iter()
                .map(|(b, norm_b)| {
                    let denominator = norm_a * norm_b;
                    (denominator > 0.0 && denominator.is_finite()).then(|| {
                        let r = a.iter().zip(b).map(|(x, y)| x * y).sum::<f64>() / denominator;
                        r.clamp(-1.0, 1.0)
                    })
                })
                .collect()
        })
        .collect()
}

/// Correlação parcial de cada par controlada por todas as outras variáveis do modelo:
/// r_ij·resto = −P_ij / √(P_ii P_jj), com P a inversa da matriz de correlações.
fn partial_correlations(isolated: &[Vec<Option<f64>>]) -> Option<Vec<Vec<Option<f64>>>> {
    let matrix: Option<Vec<Vec<f64>>> =
        isolated.iter().map(|row| row.iter().copied().collect()).collect();
    let inverse = invert_matrix(&matrix?)?;
    let size = inverse.len();
    let mut partial = vec![vec![None; size]; size];
    for i in 0..size {
        for j in 0..size {
            let scale = inverse[i][i] * inverse[j][j];
            if !(scale > 0.0 && scale.is_finite()) {
                return None;
            }
            let r = if i == j { 1.0 } else { -inverse[i][j] / scale.sqrt() };
            partial[i][j] = r.is_finite().then(|| r.clamp(-1.0, 1.0));
        }
    }
    Some(partial)
}

fn as_matrix(names: &[String], values: &[Vec<Option<f64>>]) -> Matrix {
    names
        .iter()
        .zip(values)
        .map(|(row, row_values)| {
            let cells = names
                .iter()
                .zip(row_values)
                .map(|(col, v)| (col.clone(), v.map(clean_8)))
                .collect();
            (row.clone(), cells)
        })
        .collect()
}

/// Pares de independentes com |r| > 0,80. Alerta para o avaliador; não altera o enquadramento.
fn high_pairs(independents: &[String], isolated: &[Vec<Option<f64>>]) -> Vec<Value> {
    let mut pairs = Vec::new();
    for i in 0..independents.len() {
        for j in (i + 1)..independents.len() {
            // A linha 0 da matriz é Y; as independentes começam na 1.
            if let Some(r) = isolated[i + 1][j + 1].filter(|r| r.abs() > HIGH_CORRELATION) {
                pairs.push(json!({
                    "first": independents[i],
                    "second": independents[j],
                    "value": clean_8(r),
                }));
            }
        }
    }
    pairs
}

/// Ajuste descritivo na escala de Y: R² = 1 − SQres/SQtot, correlação = √R² e
/// desvio-padrão = √(SQres/(n − p)), com Y observado e estimado na escala original.
fn estimate_scale_fit(input: &ComplementInput) -> Value {
    let n = input.observed_original.len() as f64;
    let mean = input.observed_original.iter().sum::<f64>() / n;
    let total: f64 = input.observed_original.iter().map(|y| (y - mean).powi(2)).sum();
    let residual: f64 = input
        .observed_original
        .iter()
        .zip(input.fitted_original)
        .map(|(y, fitted)| (y - fitted).powi(2))
        .sum();
    let available =
        total > 0.0 && total.is_finite() && residual.is_finite() && input.degrees_of_freedom > 0.0;
    let r_squared = available.then(|| 1.0 - residual / total);
    json!({
        "available": available,
        "unavailable_reason": (!available).then_some(
            "Y observado sem variação ou resíduos fora da resolução numérica na escala da estimativa."
        ),
        "r_squared": r_squared.map(clean_8),
        "correlation": r_squared.filter(|r2| *r2 >= 0.0).map(|r2| clean_8(r2.sqrt())),
        "standard_deviation": available
            .then(|| clean_8((residual / input.degrees_of_freedom).sqrt())),
        "degrees_of_freedom": input.degrees_of_freedom,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Resíduos padronizados exatamente no limite de cada faixa, por várias escalas de `s`:
    /// o quociente sai acima ou abaixo do limite pelo arredondamento, e a regra os conta dentro.
    #[test]
    fn residuo_no_limite_de_cada_faixa_conta_dentro_dela() {
        for s in [0.1, 0.3, 0.7, 1.0, 3.3, 17.0] {
            let residuals: Vec<f64> = NORMALITY_BANDS.iter().map(|&(limit, _)| limit * s).collect();
            let input = ComplementInput {
                dependent: "y",
                independents: &[],
                dependent_transformed: &[],
                independents_transformed: &[],
                residuals_transformed: &residuals,
                observed_original: &[],
                fitted_original: &[],
                residual_standard_error: s,
                degrees_of_freedom: 1.0,
                has_residual_variance: true,
            };
            let bands = normality_bands(&input);
            let counts: Vec<_> =
                bands["bands"].as_array().unwrap().iter().map(|b| b["count"].clone()).collect();
            assert_eq!(counts, [json!(1), json!(2), json!(3)], "s = {s}");
        }
    }
}
