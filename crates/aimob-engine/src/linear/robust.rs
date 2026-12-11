//! White sandwich estimators. Inference uses the declared residual Student degrees of freedom.
use super::math::{f_test_pvalue, student_t_pvalue};
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub struct InferenceInput<'a> {
    pub joint_test: bool,
    pub columns: &'a [Vec<f64>],
    pub inverse: &'a [Vec<f64>],
    pub residuals: &'a [f64],
    pub leverage: &'a [f64],
    pub beta: &'a [f64],
    pub names: &'a [String],
    pub critical_t: f64,
    pub available: bool,
}
#[allow(clippy::needless_range_loop)]
pub fn inference(input: InferenceInput<'_>) -> Value {
    let n = input.residuals.len();
    let p = input.beta.len();
    let df = n.saturating_sub(p) as f64;
    let mut estimates = BTreeMap::new();
    for kind in ["HC0", "HC1", "HC2", "HC3"] {
        let available = input.available
            && df > 0.0
            && (!["HC2", "HC3"].contains(&kind)
                || !input.leverage.iter().any(|h| super::influence::unit_leverage(*h)));
        if !available {
            let mut estimator = json!({"executionStatus":"skipped","reason":"Variância residual nula ou alavancagem unitária."});
            if input.joint_test {
                let (code, reason) = if df <= 0.0 {
                    (
                        "insufficient_degrees_of_freedom",
                        "Graus de liberdade residuais insuficientes para a referência F.",
                    )
                } else if input.available {
                    ("unit_leverage", "Alavancagem unitária impede a correção HC2/HC3.")
                } else {
                    (
                        "residual_variance_unavailable",
                        "Variância residual nula ou abaixo da resolução numérica.",
                    )
                };
                estimator["jointTest"] = unavailable_joint(&input, kind, df, code, reason);
            }
            estimates.insert(kind, estimator);
            continue;
        }
        let mut meat = vec![vec![0.0; p]; p];
        for row in 0..n {
            let correction = match kind {
                "HC1" => n as f64 / df,
                "HC2" => 1.0 / (1.0 - input.leverage[row]),
                "HC3" => 1.0 / (1.0 - input.leverage[row]).powi(2),
                _ => 1.0,
            };
            let weight = input.residuals[row].powi(2) * correction;
            for i in 0..p {
                for j in 0..p {
                    meat[i][j] += input.columns[i][row] * weight * input.columns[j][row];
                }
            }
        }
        let mut intermediate = vec![vec![0.0; p]; p];
        let mut covariance = vec![vec![0.0; p]; p];
        for i in 0..p {
            for j in 0..p {
                for k in 0..p {
                    intermediate[i][j] += input.inverse[i][k] * meat[k][j];
                }
            }
        }
        for i in 0..p {
            for j in 0..p {
                for k in 0..p {
                    covariance[i][j] += intermediate[i][k] * input.inverse[k][j];
                }
            }
        }
        if covariance.iter().flatten().any(|v| !v.is_finite()) {
            let reason = "Covariância excedeu a resolução numérica.";
            let mut estimator = json!({"executionStatus":"skipped","reason":reason});
            if input.joint_test {
                estimator["jointTest"] =
                    unavailable_joint(&input, kind, df, "numerical_instability", reason);
            }
            estimates.insert(kind, estimator);
            continue;
        }
        let mut coefficients = BTreeMap::new();
        for (i, name) in input.names.iter().enumerate() {
            let se = covariance[i][i].max(0.0).sqrt();
            let t = (se > 0.0).then_some(input.beta[i] / se);
            let pv = t.map(|t| student_t_pvalue(t, df)).filter(|pv| pv.is_finite());
            coefficients.insert(name,json!({"estimate":input.beta[i],"standardError":se,"tStatistic":t,"pValue":pv,
                "confidenceInterval":{"low":input.beta[i]-input.critical_t*se,"high":input.beta[i]+input.critical_t*se}}));
        }
        let mut estimator = json!({"executionStatus":"completed","covarianceMatrix":covariance,"coefficients":coefficients});
        if input.joint_test {
            estimator["jointTest"] = joint_test(&input, &covariance, kind, df);
        }
        estimates.insert(kind, estimator);
    }
    json!({"classification":"reference","distribution":"Student-t","degreesOfFreedom":df,"referenceEstimator":"HC3","estimators":estimates})
}

fn joint_metadata(input: &InferenceInput<'_>, kind: &str, df: f64) -> Value {
    let tested: Vec<_> = input.names.iter().enumerate().skip(1).collect();
    json!({
        "method": "wald_f",
        "covarianceType": kind,
        "distribution": "F",
        "testedCoefficients": tested.iter().map(|(_, name)| *name).collect::<Vec<_>>(),
        "dfNumerator": tested.len(),
        "dfDenominator": df,
        "classification": "conditional_mathematical",
        "qualification": "not_established_by_calculation",
        "hypotheses": [
            "Modelo linear e desenho de posto completo fixados.",
            "Erros independentes, momentos finitos e condições de consistência da covariância HC.",
            "Hipótese nula: todos os coeficientes explicativos são zero, excluído o intercepto.",
            "Referência F(q, n-p) aproximada; não é teste F exato em amostra finita."
        ],
        "sources": [
            {"title": "Statsmodels 0.14.6: RegressionResults.wald_test", "url": "https://www.statsmodels.org/v0.14.6/generated/statsmodels.regression.linear_model.RegressionResults.wald_test.html"},
            {"title": "Statsmodels 0.14.6: heteroscedasticity robust covariance", "url": "https://www.statsmodels.org/v0.14.6/generated/statsmodels.regression.linear_model.RegressionResults.get_robustcov_results.html"}
        ],
        "executionStatus": "skipped",
        "statistic": null,
        "waldStatistic": null,
        "pValue": null
    })
}

fn joint_test(input: &InferenceInput<'_>, covariance: &[Vec<f64>], kind: &str, df: f64) -> Value {
    let mut result = joint_metadata(input, kind, df);
    let indices: Vec<_> = input.names.iter().enumerate().skip(1).map(|(index, _)| index).collect();
    let wald = match wald_statistic(input.beta, covariance, &indices) {
        Ok(wald) => wald,
        Err((code, reason)) => return unavailable_joint(input, kind, df, code, reason),
    };
    let statistic = wald / indices.len() as f64;
    let p_value = f_test_pvalue(statistic, indices.len() as f64, df);
    if !wald.is_finite() || !p_value.is_finite() {
        result["reasonCode"] = json!("numerical_instability");
        result["reason"] = json!("Covariância restrita ou estatística não representável.");
        return result;
    }
    result["executionStatus"] = json!("completed");
    result["statistic"] = json!(statistic);
    result["waldStatistic"] = json!(wald);
    result["pValue"] = json!(p_value);
    result
}

fn unavailable_joint(
    input: &InferenceInput<'_>,
    kind: &str,
    df: f64,
    code: &str,
    reason: &str,
) -> Value {
    let mut result = joint_metadata(input, kind, df);
    result["reasonCode"] = json!(code);
    result["reason"] = json!(reason);
    result
}

#[allow(clippy::needless_range_loop)]
fn wald_statistic(
    beta: &[f64],
    covariance: &[Vec<f64>],
    indices: &[usize],
) -> Result<f64, (&'static str, &'static str)> {
    const NUMERIC: (&str, &str) = (
        "numerical_instability",
        "Covariância restrita ou estatística excedeu a resolução numérica.",
    );
    const SINGULAR: (&str, &str) = (
        "singular_restricted_covariance",
        "Covariância restrita singular ou além da resolução numérica; hipótese conjunta preservada.",
    );
    let q = indices.len();
    if q == 0 {
        return Err((
            "no_explanatory_restrictions",
            "Não há coeficientes explicativos para testar conjuntamente.",
        ));
    }
    let scales: Vec<_> = indices.iter().map(|&i| covariance[i][i].sqrt()).collect();
    if scales.iter().any(|scale| !scale.is_finite()) {
        return Err(NUMERIC);
    }
    if scales.iter().any(|scale| *scale <= 0.0) {
        return Err(SINGULAR);
    }
    // Cholesky in the dimensionless restricted correlation avoids a unit-dependent
    // pivot threshold. Every restriction stays in the factorization; no pseudoinverse.
    let tolerance = 64.0 * f64::EPSILON * q as f64;
    let mut lower = vec![vec![0.0; q]; q];
    let mut transformed = vec![0.0; q];
    for i in 0..q {
        for j in 0..=i {
            let left = covariance[indices[i]][indices[j]] / scales[i] / scales[j];
            let right = covariance[indices[j]][indices[i]] / scales[j] / scales[i];
            let correlation = 0.5 * left + 0.5 * right;
            let remainder =
                correlation - super::least_squares::sum((0..j).map(|k| lower[i][k] * lower[j][k]));
            if !remainder.is_finite() {
                return Err(NUMERIC);
            }
            if i == j && remainder <= tolerance {
                return Err(SINGULAR);
            }
            lower[i][j] = if i == j { remainder.sqrt() } else { remainder / lower[j][j] };
        }
        transformed[i] = (beta[indices[i]] / scales[i]
            - super::least_squares::sum((0..i).map(|j| lower[i][j] * transformed[j])))
            / lower[i][i];
        if !transformed[i].is_finite() {
            return Err(NUMERIC);
        }
    }
    let wald = super::least_squares::sum(transformed.iter().map(|value| value * value));
    if !wald.is_finite() || wald < 0.0 {
        return Err(NUMERIC);
    }
    Ok(wald)
}
