//! Comportamento do modelo (NBR 14653-2:2011, 9.2.1.1 b): função estimativa na escala de Y,
//! elasticidade pontual em cada avaliando e curva de resposta.
//!
//! Tudo passa pelo mesmo [`Projector`] da projeção do avaliando, para que estimativa e IC
//! coincidam por construção. Nada aqui marca requisito de enquadramento como atendido.

use super::math::clean_8;
use super::models::{NamedProjection, RegressionRequest};
use super::regression::{Estimation, estimate};
use super::transforms::{apply_transform, invert_transform};
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// Fórmula da única convenção de elasticidade exibida.
pub const ELASTICITY_FORMULA: &str = "∂Y/∂X · X/Y";
/// Número mínimo de pontos igualmente espaçados da curva de uma variável contínua.
pub const CURVE_POINTS: usize = 15;
const DISCRETE_REPRESENTATIONS: &[&str] = &["allocated_code", "adjusted_code", "dichotomous"];

/// Caminho único de projeção: escala transformada, retransformação e intervalos.
pub(crate) struct Projector<'a> {
    request: &'a RegressionRequest,
    estimation: &'a Estimation,
}

impl<'a> Projector<'a> {
    pub fn new(request: &'a RegressionRequest, estimation: &'a Estimation) -> Self {
        Self { request, estimation }
    }

    fn design_row(&self, values: &BTreeMap<String, f64>) -> Result<Vec<f64>, String> {
        let mut row = vec![1.0];
        for var in &self.request.independent_variables {
            let value = values
                .get(var)
                .copied()
                .ok_or_else(|| format!("Valor de {var} ausente no avaliando."))?;
            row.push(apply_transform(&[value], &self.estimation.transformations[var])?[0]);
        }
        Ok(row)
    }

    /// Estimativa na escala transformada de Y.
    pub fn transformed(&self, values: &BTreeMap<String, f64>) -> Result<f64, String> {
        let row = self.design_row(values)?;
        Ok(row.iter().zip(&self.estimation.beta).map(|(x, b)| x * b).sum())
    }

    /// Estimativa na escala de Y.
    pub fn point(&self, values: &BTreeMap<String, f64>) -> Result<f64, String> {
        let z = self.transformed(values)?;
        self.estimation.project_y(self.request, z)
    }

    /// Estimativa pontual, IC da média e intervalo de predição no ponto informado.
    pub fn estimate_with_intervals(&self, values: &BTreeMap<String, f64>) -> Result<Value, String> {
        let est = self.estimation;
        let dependent = self.request.dependent_transformation.as_str();
        let x_proj = self.design_row(values)?;
        let y_trans: f64 = x_proj.iter().zip(&est.beta).map(|(x, b)| x * b).sum();
        let request = self.request;
        let clean_8 = |value: f64| super::regression::publish(request, value);
        let y_orig = est.project_y(request, y_trans)?;
        let mut var_proj = 0.0;
        for (i, xi) in x_proj.iter().enumerate() {
            for (j, xj) in x_proj.iter().enumerate() {
                var_proj += xi * est.xtx_inv[i][j] * xj;
            }
        }
        // Mean confidence and individual prediction intervals are different quantities.
        let se_mean = (est.mse * var_proj.max(0.0)).sqrt();
        let interval = |se: f64| -> Result<Value, String> {
            if !est.has_residual_variance {
                return Err("Variância residual nula ou abaixo da resolução numérica.".into());
            }
            let lower = y_trans - est.t_crit * se;
            let upper = y_trans + est.t_crit * se;
            let (low, high) = if request.retransformation_contract.is_some() {
                super::retransformation::interval(lower, upper, dependent, est.inverse_branch)?
            } else {
                if (dependent == "inverse" && lower <= 0.0 && upper >= 0.0)
                    || (dependent == "sqrt" && lower < 0.0)
                {
                    return Err(
                        "Intervalo cruza descontinuidade ou domínio inválido da inversão.".into()
                    );
                }
                let low = invert_transform(&[lower], dependent)?[0];
                let high = invert_transform(&[upper], dependent)?[0];
                (low, high)
            };
            Ok(json!({"low":clean_8(low.min(high)),"high":clean_8(low.max(high))}))
        };
        // The mean estimators have no qualified classical CI; the conservative joint region of the
        // lognormal mean is complementary evidence, never a relabelled classical interval.
        let confidence = match super::retransformation::confidence_unavailable_reason(
            &request.retransformation_method,
        ) {
            Some(reason) => Err(reason.to_string()),
            None => interval(se_mean),
        };
        let prediction = interval((est.mse * (1.0 + var_proj.max(0.0))).sqrt());
        let width = confidence.as_ref().ok().and_then(|ci| {
            if y_orig == 0.0 {
                None
            } else {
                Some(clean_8((ci["high"].as_f64()? - ci["low"].as_f64()?) / y_orig.abs() * 100.0))
            }
        });
        let mut projected = json!({
            "point_estimate": clean_8(y_orig),
            "point_estimate_transformed": clean_8(y_trans),
            "confidence_interval": confidence.as_ref().ok(),
            "prediction_interval": prediction.as_ref().ok(),
            "interval_unavailable_reason": confidence.err(),
            "relative_width": width,
        });
        if request.retransformation_contract.is_some() {
            projected["prediction_interval_unavailable_reason"] = json!(prediction.err());
        }
        if request.lognormal_interval_contract.is_some() {
            let evidence = super::lognormal_interval::calculate(
                request,
                y_trans,
                est.mse,
                var_proj.max(0.0),
                est.df_resid,
            );
            projected["lognormal_mean_interval"] =
                serde_json::to_value(evidence).map_err(|error| error.to_string())?;
            projected["interval_unavailable_reason"] =
                json!(super::lognormal_interval::blocked_reason());
        }
        Ok(projected)
    }
}

fn representation<'r>(request: &'r RegressionRequest, key: &str) -> Option<&'r str> {
    request
        .variable_definitions
        .iter()
        .find(|definition| definition["key"] == key)
        .and_then(|definition| definition["representation"].as_str())
}

fn label(request: &RegressionRequest, key: &str) -> String {
    request
        .variable_definitions
        .iter()
        .find(|definition| definition["key"] == key)
        .and_then(|definition| definition["label"].as_str())
        .filter(|text| !text.trim().is_empty())
        .unwrap_or(key)
        .to_string()
}

fn dependent_label(request: &RegressionRequest) -> String {
    request
        .dependent_variable_definition
        .as_ref()
        .and_then(|definition| definition["label"].as_str())
        .filter(|text| !text.trim().is_empty())
        .unwrap_or(&request.dependent_variable)
        .to_string()
}

/// dY/dz para Y = h⁻¹(z).
fn dependent_derivative(kind: &str, z: f64, y: f64) -> f64 {
    match kind {
        "log" => y,
        "log10" => std::f64::consts::LN_10 * y,
        "inverse" => -1.0 / z.powi(2),
        "square" => 1.0 / (2.0 * y),
        "sqrt" => 2.0 * z,
        // 1/g′(Y): Y = ±1/√z and Y = 1/z².
        "inverse_square" => -y.powi(3) / 2.0,
        "inverse_sqrt" => -2.0 / z.powi(3),
        _ => 1.0,
    }
}

/// dg/dx da transformação g aplicada à regressora.
fn regressor_derivative(kind: &str, x: f64) -> f64 {
    match kind {
        "log" => 1.0 / x,
        "log10" => 1.0 / (std::f64::consts::LN_10 * x),
        "inverse" => -1.0 / x.powi(2),
        "square" => 2.0 * x,
        "sqrt" => 1.0 / (2.0 * x.sqrt()),
        "inverse_square" => -2.0 / x.powi(3),
        "inverse_sqrt" => -0.5 / (x * x.sqrt()),
        _ => 1.0,
    }
}

/// Whether the section publishes the declared lognormal mean: from `y-retransformation/1.1.0`
/// on. Executions under 1.0.0 keep the simple inverse they always published.
fn publishes_lognormal_mean(request: &RegressionRequest) -> bool {
    request.retransformation_method == "lognormal_mean"
        && request
            .retransformation_contract
            .as_ref()
            .is_some_and(|reference| *reference != super::retransformation::historical_contract())
}

fn unavailable(reason: &str) -> Value {
    json!({"value": null, "unavailable_reason": reason})
}

/// Elasticidade pontual ∂Y/∂X · X/Y de cada regressora no ponto, com as demais fixas.
/// Retorna a estimativa no ponto (quando existe) e, por variável, o valor ou o motivo da ausência.
pub(crate) fn elasticities_at(
    request: &RegressionRequest,
    projector: &Projector,
    values: &BTreeMap<String, f64>,
) -> (Option<f64>, BTreeMap<String, Value>) {
    let all = |reason: &str| {
        request.independent_variables.iter().map(|var| (var.clone(), unavailable(reason))).collect()
    };
    let z = match projector.transformed(values) {
        Ok(z) => z,
        Err(reason) => return (None, all(&reason)),
    };
    let scale = request.dependent_transformation.as_str();
    let reading = match projector.estimation.smearing(request) {
        // Y is the average of g⁻¹(z + eᵢ), and its derivative is the average of the derivatives.
        Some(smearing) => smearing
            .point(z)
            .and_then(|y| Ok((y, smearing.average(z, |z, y| dependent_derivative(scale, z, y))?))),
        // exp(a·z + a²·s²/2) has derivative a·Y in z, exactly as the simple inverse.
        None if publishes_lognormal_mean(request) => projector
            .estimation
            .project_y(request, z)
            .map(|y| (y, dependent_derivative(scale, z, y))),
        None => invert_transform(&[z], scale).map(|y| (y[0], dependent_derivative(scale, z, y[0]))),
    };
    let (y, dy_dz) = match reading {
        Ok(reading) => reading,
        Err(reason) => return (None, all(&reason)),
    };
    if y == 0.0 {
        return (Some(0.0), all("Estimativa nula no ponto: a elasticidade não é definida."));
    }
    let elasticities = request
        .independent_variables
        .iter()
        .enumerate()
        .map(|(index, var)| {
            if representation(request, var) == Some("dichotomous") {
                return (
                    var.clone(),
                    unavailable(
                        "Variável dicotômica: a derivada não é definida entre 0 e 1; leia a curva de resposta.",
                    ),
                );
            }
            let x = values[var];
            let derivative = regressor_derivative(&projector.estimation.transformations[var], x);
            let elasticity = dy_dz * projector.estimation.beta[index + 1] * derivative * x / y;
            let value = if elasticity.is_finite() {
                json!({"value": clean_8(elasticity), "unavailable_reason": null})
            } else {
                unavailable("Derivada indefinida no ponto.")
            };
            (var.clone(), value)
        })
        .collect();
    (Some(y), elasticities)
}

fn sample_means(estimation: &Estimation) -> BTreeMap<String, f64> {
    estimation
        .raw_columns
        .iter()
        .map(|(key, column)| (key.clone(), column.iter().sum::<f64>() / column.len() as f64))
        .collect()
}

/// Ponto da elasticidade legada (`elasticities`): avaliando principal ou média das regressoras.
pub(crate) fn primary_point(
    request: &RegressionRequest,
    estimation: &Estimation,
) -> BTreeMap<String, f64> {
    request.projection.clone().unwrap_or_else(|| sample_means(estimation))
}

fn elasticity_points(request: &RegressionRequest, projector: &Projector) -> Vec<Value> {
    let points: Vec<(Value, Value, &str, BTreeMap<String, f64>)> =
        if !request.projections.is_empty() {
            request
                .projections
                .iter()
                .map(|subject| {
                    (
                        json!(subject.subject_property_id),
                        json!(subject.designation),
                        "subject",
                        subject.values.clone(),
                    )
                })
                .collect()
        } else if let Some(values) = &request.projection {
            vec![(Value::Null, Value::Null, "subject", values.clone())]
        } else {
            vec![(Value::Null, Value::Null, "sample_mean", sample_means(projector.estimation))]
        };
    points
        .into_iter()
        .map(|(id, designation, kind, values)| {
            let (estimate, elasticities) = elasticities_at(request, projector, &values);
            let at: BTreeMap<_, _> = request
                .independent_variables
                .iter()
                .filter_map(|var| values.get(var).map(|value| (var.clone(), clean_8(*value))))
                .collect();
            json!({
                "point_kind": kind,
                "subject_property_id": id,
                "designation": designation,
                "values": at,
                "estimate": estimate.filter(|y| y.is_finite()).map(clean_8),
                "elasticities": elasticities,
            })
        })
        .collect()
}

/// Número em notação brasileira com oito algarismos significativos e ao menos duas casas.
fn decimal(value: f64) -> String {
    let magnitude = if value == 0.0 { 1 } else { value.abs().log10().floor() as i32 + 1 };
    let places = (8 - magnitude).clamp(2, 20) as usize;
    format!("{:.*}", places, value.abs()).replace('.', ",")
}

fn grouped(label: &str) -> String {
    if label.chars().all(char::is_alphanumeric) { label.to_string() } else { format!("({label})") }
}

fn term(kind: &str, label: &str) -> (bool, String) {
    match kind {
        "log" => (false, format!("ln({label})")),
        "log10" => (false, format!("log({label})")),
        "inverse" => (true, grouped(label)),
        "square" => (false, format!("{}²", grouped(label))),
        "sqrt" => (false, format!("√({label})")),
        "inverse_square" => (true, format!("{}²", grouped(label))),
        "inverse_sqrt" => (true, format!("√({label})")),
        _ => (false, label.to_string()),
    }
}

/// Função estimativa montada a partir dos coeficientes e das transformações declaradas.
pub(crate) fn estimating_function(request: &RegressionRequest, estimation: &Estimation) -> Value {
    let beta = &estimation.beta;
    let mut expression = format!("{}{}", if beta[0] < 0.0 { "−" } else { "" }, decimal(beta[0]));
    for (index, var) in request.independent_variables.iter().enumerate() {
        let coefficient = beta[index + 1];
        let (divides, factor) = term(&estimation.transformations[var], &label(request, var));
        let sign = if coefficient < 0.0 { "−" } else { "+" };
        let operator = if divides { "/" } else { "·" };
        expression.push_str(&format!(" {sign} {}{operator}{factor}", decimal(coefficient)));
    }
    let y = dependent_label(request);
    // Under the smearing Y is an average over the residuals, not the inverse of the equation.
    let smearing = request.retransformation_method == "smearing";
    // Under the lognormal mean Y = exp(a·z + a²·s²/2), that is 10^(z + ln(10)·s²/2) in log10.
    let inner = if smearing {
        format!("{expression} + eᵢ")
    } else if publishes_lognormal_mean(request) {
        let variance = decimal(estimation.mse);
        let factor = if request.dependent_transformation == "log10" { "ln(10)·" } else { "" };
        format!("{expression} + {factor}{variance}/2")
    } else {
        expression.clone()
    };
    let average = if smearing { "(1/n)·Σ " } else { "" };
    let (transformed_side, original_side) = match request.dependent_transformation.as_str() {
        "log" => (format!("ln({y})"), format!("exp({inner})")),
        "log10" => (format!("log({y})"), format!("10^({inner})")),
        "inverse" => (format!("1/{}", grouped(&y)), format!("1/({inner})")),
        "square" => (format!("{}²", grouped(&y)), format!("√({inner})")),
        "sqrt" => (format!("√({y})"), format!("({inner})²")),
        "inverse_square" => (format!("1/{}²", grouped(&y)), format!("1/√({inner})")),
        "inverse_sqrt" => (format!("1/√({y})"), format!("1/({inner})²")),
        _ => (y.clone(), inner),
    };
    json!({
        "dependent_scale": format!("{y} = {average}{original_side}"),
        "transformed_scale": format!("{transformed_side} = {expression}"),
        "dependent_transformation": request.dependent_transformation,
    })
}

/// Seção de comportamento do modelo publicada com o resultado da regressão.
pub(crate) fn describe(request: &RegressionRequest, projector: &Projector) -> Value {
    json!({
        "estimating_function": estimating_function(request, projector.estimation),
        "elasticity": {
            "formula": ELASTICITY_FORMULA,
            "convention": "Elasticidade pontual: variação percentual da estimativa de Y para +1 % na regressora, derivada no ponto, com as demais regressoras fixas.",
            "points": elasticity_points(request, projector),
        },
    })
}

fn sample_range(estimation: &Estimation, var: &str) -> (f64, f64) {
    let column = &estimation.raw_columns[var];
    (
        column.iter().copied().fold(f64::INFINITY, f64::min),
        column.iter().copied().fold(f64::NEG_INFINITY, f64::max),
    )
}

fn extrapolated_variables(
    request: &RegressionRequest,
    estimation: &Estimation,
    values: &BTreeMap<String, f64>,
) -> Vec<String> {
    request
        .independent_variables
        .iter()
        .filter(|var| {
            let (minimum, maximum) = sample_range(estimation, var);
            values.get(*var).is_some_and(|value| *value < minimum || *value > maximum)
        })
        .cloned()
        .collect()
}

/// Curva de resposta sob demanda: a variável percorre a faixa amostral e as demais ficam no
/// avaliando. Pontos fora do domínio da transformação são excluídos com o motivo.
pub fn response_curve(
    request: &RegressionRequest,
    subject: &NamedProjection,
    variable: &str,
) -> Result<Value, String> {
    if !request.independent_variables.iter().any(|var| var == variable) {
        return Err(format!("A variável '{variable}' não é regressora do modelo."));
    }
    let subject_value = *subject
        .values
        .get(variable)
        .ok_or_else(|| format!("Valor de {variable} ausente no avaliando."))?;
    let estimation = estimate(request)?;
    let projector = Projector::new(request, &estimation);
    let (minimum, maximum) = sample_range(&estimation, variable);
    let discrete = representation(request, variable)
        .is_some_and(|kind| DISCRETE_REPRESENTATIONS.contains(&kind));
    let mut grid: Vec<f64> = if discrete {
        let mut codes = estimation.raw_columns[variable].clone();
        codes.sort_by(f64::total_cmp);
        codes.dedup();
        codes
    } else {
        (0..CURVE_POINTS)
            .map(|step| minimum + (maximum - minimum) * step as f64 / (CURVE_POINTS - 1) as f64)
            .collect()
    };
    if !grid.contains(&subject_value) {
        grid.push(subject_value);
        grid.sort_by(f64::total_cmp);
    }
    let mut points = Vec::new();
    let mut excluded = Vec::new();
    for x in grid {
        let is_subject = x == subject_value;
        let mut values = subject.values.clone();
        values.insert(variable.to_string(), x);
        match projector.estimate_with_intervals(&values) {
            Ok(projected) => {
                let outside = extrapolated_variables(request, &estimation, &values);
                points.push(json!({
                    "value": clean_8(x),
                    "estimate": projected["point_estimate"],
                    "confidence_interval": projected["confidence_interval"],
                    "prediction_interval": projected["prediction_interval"],
                    "interval_unavailable_reason": projected["interval_unavailable_reason"],
                    "is_subject": is_subject,
                    "extrapolation": !outside.is_empty(),
                    "extrapolated_variables": outside,
                }));
            }
            Err(reason) => excluded.push(json!({
                "value": clean_8(x),
                "is_subject": is_subject,
                "reason": reason,
            })),
        }
    }
    Ok(json!({
        "variable": variable,
        "variable_label": label(request, variable),
        "transformation": estimation.transformations[variable],
        "subject_property_id": subject.subject_property_id,
        "designation": subject.designation,
        "subject_value": clean_8(subject_value),
        "confidence_level": request.confidence_level,
        "discrete": discrete,
        "sample_range": {"minimum": clean_8(minimum), "maximum": clean_8(maximum)},
        "points": points,
        "excluded": excluded,
    }))
}
