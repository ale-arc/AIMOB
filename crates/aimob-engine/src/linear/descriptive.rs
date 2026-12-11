//! Estatística descritiva da amostra publicada junto com a regressão: medidas resumo,
//! distribuição de frequências (Sturges, classes de largura igual) e matriz de correlação
//! das regressoras na escala original. Nada aqui depende do ajuste.

use super::math::clean_8;
use std::collections::BTreeMap;

type Rows = [BTreeMap<String, f64>];

fn sturges_class_count(n: usize) -> usize {
    if n <= 1 { 1 } else { (1.0 + 3.322 * (n as f64).log10()).round().max(1.0) as usize }
}

fn quantile_sorted(sorted: &[f64], q: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    if sorted.len() == 1 {
        return sorted[0];
    }
    let idx = q * ((sorted.len() - 1) as f64);
    let low = idx.floor() as usize;
    let high = idx.ceil() as usize;
    let weight = idx - (low as f64);
    sorted[low] * (1.0 - weight) + sorted[high] * weight
}

/// Variáveis na ordem publicada: a dependente primeiro, depois as regressoras.
pub(crate) fn published_variables(dependent: &str, independent: &[String]) -> Vec<String> {
    let mut all_vars: Vec<String> = vec![dependent.to_string()];
    all_vars.extend(independent.iter().cloned());
    all_vars
}

/// Medidas resumo por variável; as linhas já foram validadas como completas e finitas.
pub(crate) fn descriptive_statistics(
    rows: &Rows,
    all_vars: &[String],
) -> BTreeMap<String, serde_json::Value> {
    let mut descriptive = BTreeMap::new();
    for var in all_vars {
        let vals: Vec<f64> = rows.iter().map(|r| *r.get(var).unwrap()).collect();
        let mut sorted = vals.clone();
        sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let count = vals.len();
        let mean = vals.iter().sum::<f64>() / (count as f64);
        let variance =
            vals.iter().map(|&v| (v - mean) * (v - mean)).sum::<f64>() / ((count - 1) as f64);
        let std_dev = variance.sqrt();
        let median = quantile_sorted(&sorted, 0.5);
        let q1 = quantile_sorted(&sorted, 0.25);
        let q3 = quantile_sorted(&sorted, 0.75);
        let min_v = sorted[0];
        let max_v = sorted[count - 1];

        descriptive.insert(
            var.clone(),
            serde_json::json!({
                "count": count,
                "mean": clean_8(mean),
                "median": clean_8(median),
                "standard_deviation": clean_8(std_dev),
                "minimum": clean_8(min_v),
                "first_quartile": clean_8(q1),
                "third_quartile": clean_8(q3),
                "maximum": clean_8(max_v),
            }),
        );
    }
    descriptive
}

/// Distribuição de frequências por variável, com o número de classes de Sturges.
pub(crate) fn frequency_distributions(
    rows: &Rows,
    all_vars: &[String],
) -> BTreeMap<String, serde_json::Value> {
    let mut freq_dist = BTreeMap::new();
    for var in all_vars {
        let vals: Vec<f64> = rows.iter().map(|r| *r.get(var).unwrap()).collect();
        let mut sorted = vals.clone();
        sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let n_classes = sturges_class_count(vals.len());
        let min_v = sorted[0];
        let max_v = sorted[sorted.len() - 1];
        let width = if max_v > min_v { (max_v - min_v) / (n_classes as f64) } else { 1.0 };
        let mut bins = Vec::new();
        let mut cum_count = 0;
        for c in 0..n_classes {
            let lower = min_v + (c as f64) * width;
            let upper = if c == n_classes - 1 { max_v } else { lower + width };
            let count = vals
                .iter()
                .filter(|&&v| {
                    if c == n_classes - 1 {
                        v >= lower && v <= upper
                    } else {
                        v >= lower && v < upper
                    }
                })
                .count();
            cum_count += count;
            bins.push(serde_json::json!({
                "lower_bound": clean_8(lower),
                "upper_bound": clean_8(upper),
                "absolute_frequency": count,
                "relative_percent": clean_8((count as f64 / vals.len() as f64) * 100.0),
                "cumulative_percent": clean_8((cum_count as f64 / vals.len() as f64) * 100.0),
            }));
        }
        freq_dist.insert(
            var.clone(),
            serde_json::json!({
                "method": "sturges_equal_width",
                "bins": bins,
            }),
        );
    }
    freq_dist
}

/// Correlação de Pearson entre as regressoras na escala original (1 quando a variância é nula).
pub(crate) fn correlation_matrix(
    independent: &[String],
    raw_columns: &BTreeMap<String, Vec<f64>>,
    nobs: usize,
) -> BTreeMap<String, BTreeMap<String, Option<f64>>> {
    let n_f = nobs as f64;
    let mut corr_matrix = BTreeMap::new();
    for row_var in independent {
        let mut row_map = BTreeMap::new();
        let x1 = raw_columns.get(row_var).unwrap();
        let m1 = x1.iter().sum::<f64>() / n_f;
        for col_var in independent {
            let x2 = raw_columns.get(col_var).unwrap();
            let m2 = x2.iter().sum::<f64>() / n_f;
            let mut num = 0.0;
            let mut d1 = 0.0;
            let mut d2 = 0.0;
            for i in 0..nobs {
                num += (x1[i] - m1) * (x2[i] - m2);
                d1 += (x1[i] - m1) * (x1[i] - m1);
                d2 += (x2[i] - m2) * (x2[i] - m2);
            }
            let r = if d1 > 0.0 && d2 > 0.0 { num / (d1 * d2).sqrt() } else { 1.0 };
            row_map.insert(col_var.clone(), Some(clean_8(r)));
        }
        corr_matrix.insert(row_var.clone(), row_map);
    }
    corr_matrix
}
