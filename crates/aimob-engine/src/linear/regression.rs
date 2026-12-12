//! Ordinary Least Squares (OLS) regression engine.
//!
//! Implements OLS model fitting, ANOVA, fit statistics, coefficient statistics,
//! influence diagnostics, statistical test diagnostics, projections, and compliance.

use super::descriptive;
use super::math::{chi2_pvalue, f_test_pvalue, solve_and_invert, student_t_pvalue};
use super::models::{RegressionRequest, RegressionResult};
use super::transforms::{apply_transform, invert_transform, log_jacobian_sum};
use std::collections::BTreeMap;

use super::math::clean_8;

/// Ordinary least squares fit on the transformed scale, shared by the full result and by
/// on-demand readings (response curve) so both use the same parameters by construction.
pub(crate) struct Estimation {
    pub nobs: usize,
    pub p: usize,
    pub dep_orig: Vec<f64>,
    pub transformations: BTreeMap<String, String>,
    pub raw_columns: BTreeMap<String, Vec<f64>>,
    pub exog_cols: Vec<Vec<f64>>,
    pub xtx: Vec<Vec<f64>>,
    pub beta: Vec<f64>,
    pub xtx_inv: Vec<Vec<f64>>,
    pub fitted_trans: Vec<f64>,
    pub residuals_trans: Vec<f64>,
    pub df_resid: f64,
    pub ssr: f64,
    pub tss: f64,
    pub mse: f64,
    pub has_residual_variance: bool,
    pub t_crit: f64,
    /// Reciprocal condition of the QR fit when the numerical contract is declared.
    pub reciprocal_condition: Option<f64>,
    /// Inverse branch of Y identified on the sample under the retransformation contract.
    pub inverse_branch: Option<super::transforms::InverseBranch>,
}
/// Producer version that publishes the inference contract, its scope and the effective policy.
pub const INFERENCE_PRODUCER: &str = "2.8.0";
/// Producer version that also publishes the complementary diagnostics and the robust Wald F.
pub const DIAGNOSTICS_PRODUCER: &str = "2.9.0";
/// Producer version that fits under the numerical contract (pivoted QR), qualifies the
/// retransformation of Y and publishes the conservative lognormal-mean interval.
pub const RETRANSFORMATION_PRODUCER: &str = "2.10.0";
/// Producer whose result freezes review requirements by relevance for the professional act.
pub const REVIEW_PRODUCER: &str = "2.11.0";

/// Distância mínima entre o R² da regressão auxiliar e 1 para o VIF ser publicado. Abaixo
/// dela o VIF passaria de 1e6 e deixa de ser medida representável: sai indisponível (#54).
pub const VIF_AUXILIARY_TOLERANCE: f64 = 1e-6;
const VIF_UNAVAILABLE: &str = "R² da regressão auxiliar unitário ou numericamente unitário: colinearidade exata ou quase exata, VIF não representável.";

/// Publication rule: legacy commands round to 8 decimals; the numerical contract preserves
/// nonzero magnitudes that rounding would erase.
pub(crate) fn publish(request: &RegressionRequest, value: f64) -> f64 {
    if request.numerical_contract.is_some() {
        super::least_squares::publish(value, 8)
    } else {
        clean_8(value)
    }
}

impl Estimation {
    /// Y on the original scale for a transformed mean, under the declared estimator.
    pub(crate) fn project_y(&self, request: &RegressionRequest, mean: f64) -> Result<f64, String> {
        if let Some(smearing) = self.smearing(request) {
            smearing.point(mean)
        } else if request.retransformation_contract.is_some() {
            super::retransformation::point(
                mean,
                self.mse,
                &request.dependent_transformation,
                &request.retransformation_method,
                self.inverse_branch,
                true,
            )
        } else {
            Ok(invert_transform(&[mean], &request.dependent_transformation)?[0])
        }
    }

    /// The smearing of this fit, when it is the declared estimator of Y.
    pub(crate) fn smearing<'a>(
        &'a self,
        request: &'a RegressionRequest,
    ) -> Option<super::retransformation::Smearing<'a>> {
        (request.retransformation_method == "smearing").then(|| super::retransformation::Smearing {
            residuals: &self.residuals_trans,
            element_ids: request.element_ids.as_ref(),
            scale: &request.dependent_transformation,
            branch: self.inverse_branch,
        })
    }
}

#[allow(clippy::needless_range_loop)]
pub(crate) fn estimate(request: &RegressionRequest) -> Result<Estimation, String> {
    validate_contracts(request)?;
    if !request.confidence_level.is_finite() || !(0.5..1.0).contains(&request.confidence_level) {
        return Err("Nível de confiança inválido.".into());
    }
    if request.independent_variables.is_empty()
        || request.independent_variables.iter().any(|key| key == &request.dependent_variable)
        || request.independent_variables.iter().collect::<std::collections::BTreeSet<_>>().len()
            != request.independent_variables.len()
    {
        return Err("Regressoras inválidas, repetidas ou iguais à dependente.".into());
    }
    let nobs = request.rows.len();
    if nobs < 4 {
        return Err("A regressão linear exige ao menos 4 observações.".to_string());
    }

    let p = request.independent_variables.len() + 1;
    if nobs <= p {
        return Err("Graus de liberdade insuficientes: o número de observações deve ser superior ao número de parâmetros.".to_string());
    }

    if let Some(ids) = &request.element_ids {
        if ids.len() != nobs {
            return Err(
                "É necessário fornecer um identificador para cada elemento da amostra.".to_string()
            );
        }
        let mut seen = std::collections::BTreeSet::new();
        for id in ids {
            if !seen.insert(id) {
                return Err("Identificadores de elementos não podem ser repetidos.".to_string());
            }
        }
    }

    let dep_orig: Vec<f64> = request
        .rows
        .iter()
        .map(|r| {
            r.get(&request.dependent_variable).copied().ok_or_else(|| {
                format!("Variável dependente '{}' ausente.", request.dependent_variable)
            })
        })
        .collect::<Result<Vec<f64>, String>>()?;

    let dep_trans = apply_transform(&dep_orig, &request.dependent_transformation)?;
    let inverse_branch = if request.retransformation_contract.is_some() {
        super::retransformation::branch_for(
            &request.retransformation_method,
            &dep_orig,
            &request.dependent_transformation,
        )?
    } else {
        None
    };
    let dep_min = dep_trans.iter().copied().fold(f64::INFINITY, f64::min);
    let dep_max = dep_trans.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    if (dep_max - dep_min).abs() < 1e-14 {
        return Err("A variável dependente não apresenta variação na amostra.".to_string());
    }

    let mut transformations = BTreeMap::new();
    let mut raw_columns = BTreeMap::new();
    for var in &request.independent_variables {
        let t = request.transformations.get(var).cloned().unwrap_or_else(|| "identity".to_string());
        transformations.insert(var.clone(), t);

        let col: Vec<f64> = request
            .rows
            .iter()
            .map(|r| {
                r.get(var).copied().ok_or_else(|| format!("Variável independente '{var}' ausente."))
            })
            .collect::<Result<Vec<f64>, String>>()?;
        raw_columns.insert(var.clone(), col);
    }

    // Build design matrix X (exog): column 0 is 1.0, columns 1..=k are transformed independent variables
    let mut exog_cols = vec![vec![1.0; nobs]];
    for var in &request.independent_variables {
        let raw = raw_columns.get(var).unwrap();
        let trans = transformations.get(var).unwrap();
        let transformed = apply_transform(raw, trans)?;
        let min_v = transformed.iter().copied().fold(f64::INFINITY, f64::min);
        let max_v = transformed.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        if (max_v - min_v).abs() < 1e-14 {
            return Err(format!(
                "A variável '{var}' não apresenta variação após a transformação aplicada."
            ));
        }
        exog_cols.push(transformed);
    }

    // Compute XtX and Xty
    let mut xtx = vec![vec![0.0; p]; p];
    let mut xty = vec![0.0; p];
    for i in 0..p {
        for j in 0..p {
            let mut sum = 0.0;
            for row in 0..nobs {
                sum += exog_cols[i][row] * exog_cols[j][row];
            }
            xtx[i][j] = sum;
        }
        let mut sum = 0.0;
        for row in 0..nobs {
            sum += exog_cols[i][row] * dep_trans[row];
        }
        xty[i] = sum;
    }

    // The numerical contract fits by pivoted QR without forming X'X; the legacy normal
    // equations stay for commands that do not declare it.
    let core = match request.numerical_contract {
        Some(_) => Some(
            super::least_squares::fit(&exog_cols[1..], &dep_trans)
                .map_err(|reason| format!("{}: {reason}", reason.code()))?,
        ),
        None => None,
    };
    if core.is_none() && !xtx.iter().flatten().chain(&xty).all(|value| value.is_finite()) {
        return Err("A matriz do modelo excedeu a resolução numérica.".into());
    }
    let (beta, xtx_inv) = match &core {
        Some(fit) => (fit.coefficients.clone(), fit.inverse.clone()),
        None => solve_and_invert(&xtx, &xty).ok_or_else(|| {
            "A matriz do modelo é singular; revise regressoras e transformações.".to_string()
        })?,
    };
    if !beta.iter().chain(xtx_inv.iter().flatten()).all(|value| value.is_finite()) {
        return Err("O ajuste não produziu parâmetros finitos.".into());
    }

    // Fitted values and residuals on transformed scale
    let mut fitted_trans = vec![0.0; nobs];
    let mut residuals_trans = vec![0.0; nobs];
    for row in 0..nobs {
        let mut y_hat = 0.0;
        for j in 0..p {
            y_hat += exog_cols[j][row] * beta[j];
        }
        fitted_trans[row] = y_hat;
        residuals_trans[row] = dep_trans[row] - y_hat;
    }

    if let Some(fit) = &core {
        fitted_trans.clone_from(&fit.fitted);
        residuals_trans.clone_from(&fit.residuals);
    }
    let df_resid = (nobs - p) as f64;
    let ssr: f64 = residuals_trans.iter().map(|&e| e * e).sum();
    let y_mean = dep_trans.iter().sum::<f64>() / (nobs as f64);
    let tss: f64 = dep_trans.iter().map(|&y| (y - y_mean) * (y - y_mean)).sum();
    let (ssr, tss) = core.as_ref().map(|fit| (fit.sse, fit.tss)).unwrap_or((ssr, tss));
    let mse = ssr / df_resid;
    if !ssr.is_finite() || !tss.is_finite() {
        return Err("A variância do modelo excedeu a resolução numérica.".into());
    }
    let has_residual_variance = core
        .as_ref()
        .map(|fit| fit.has_residual_variance)
        .unwrap_or(ssr > 1e-20 * tss.abs().max(1.0));
    // Critical t for confidence interval (default 0.80 -> two-tailed 0.10).
    let alpha = 1.0 - request.confidence_level;
    let t_crit = crate::factors::math::student_t_ppf(1.0 - alpha / 2.0, df_resid);
    Ok(Estimation {
        nobs,
        p,
        dep_orig,
        transformations: transformations.clone(),
        raw_columns,
        exog_cols,
        xtx,
        beta,
        xtx_inv,
        fitted_trans,
        residuals_trans,
        df_resid,
        ssr,
        tss,
        mse,
        has_residual_variance,
        t_crit,
        reciprocal_condition: core.as_ref().map(|fit| fit.reciprocal_condition),
        inverse_branch,
    })
}

/// Contract admission shared by queue admission and execution: numerical, retransformation
/// and lognormal-interval leaves must be sealed and mutually consistent.
pub fn validate_contracts(request: &RegressionRequest) -> Result<(), String> {
    super::least_squares::validate(request.numerical_contract.as_ref())?;
    if request.retransformation_contract.is_some() && request.numerical_contract.is_none() {
        return Err("Contrato de retransformação exige o contrato numérico compartilhado.".into());
    }
    super::retransformation::validate(
        request.retransformation_contract.as_ref(),
        &request.retransformation_method,
        request.retransformation_assumptions.as_ref(),
        &request.dependent_transformation,
    )?;
    if request.retransformation_contract.is_some() {
        // An unidentifiable inverse branch is refused at admission, not after queueing.
        let y: Vec<f64> = request
            .rows
            .iter()
            .filter_map(|row| row.get(&request.dependent_variable).copied())
            .collect();
        super::retransformation::branch_for(
            &request.retransformation_method,
            &y,
            &request.dependent_transformation,
        )?;
    }
    super::lognormal_interval::validate(request)?;
    super::review_requirements::validate(
        request.review_contract.as_ref(),
        request.inference_contract.is_some(),
        request.diagnostics_contract.is_some(),
    )?;
    if request.review_contract.is_some() && request.numerical_contract.is_none() {
        return Err("Revisão tipada exige o contrato numérico.".into());
    }
    Ok(())
}

#[allow(clippy::needless_range_loop)]
pub fn fit_linear_regression(request: &RegressionRequest) -> Result<RegressionResult, String> {
    let effective_policy = super::inference_scope::admit(request)?;
    super::diagnostics::admit(request)?;
    let screening = super::policy::Screening(effective_policy.as_ref());
    let estimation = estimate(request)?;
    let clean_8 = |value: f64| publish(request, value);
    let Estimation {
        nobs,
        p,
        ref dep_orig,
        ref transformations,
        ref raw_columns,
        ref exog_cols,
        ref xtx,
        ref beta,
        ref xtx_inv,
        ref fitted_trans,
        ref residuals_trans,
        df_resid,
        ssr,
        tss,
        mse,
        has_residual_variance,
        t_crit,
        ..
    } = estimation;

    // Inverted fitted values and residuals on original scale
    let fitted_orig: Vec<f64> = fitted_trans
        .iter()
        .map(|value| estimation.project_y(request, *value))
        .collect::<Result<_, _>>()?;
    let mut residuals_orig = vec![0.0; nobs];
    for row in 0..nobs {
        residuals_orig[row] = dep_orig[row] - fitted_orig[row];
    }

    let df_model = (p - 1) as f64;
    let ess = (tss - ssr).max(0.0);
    let r2 = if tss > 0.0 { 1.0 - (ssr / tss) } else { 0.0 };
    let r2adj = if tss > 0.0 { 1.0 - (ssr / df_resid) / (tss / ((nobs - 1) as f64)) } else { 0.0 };
    let mult_corr = r2.max(0.0).sqrt();

    let f_stat = if mse > 0.0 { (ess / df_model) / mse } else { 0.0 };
    let model_p_val = f_test_pvalue(f_stat, df_model, df_resid);

    // Coefficients statistics
    let names: Vec<String> = std::iter::once("intercept".to_string())
        .chain(request.independent_variables.iter().cloned())
        .collect();

    let mut coefficients = BTreeMap::new();
    let mut standard_errors = BTreeMap::new();
    let mut p_values = BTreeMap::new();
    let mut coef_stats = BTreeMap::new();

    for (j, name) in names.iter().enumerate() {
        let est = beta[j];
        let se = (mse * xtx_inv[j][j]).max(0.0).sqrt();
        let t_val = if se > 0.0 { est / se } else { 0.0 };
        let p_val = student_t_pvalue(t_val, df_resid);

        coefficients.insert(name.clone(), clean_8(est));
        standard_errors.insert(name.clone(), Some(clean_8(se)));
        p_values.insert(name.clone(), has_residual_variance.then_some(clean_8(p_val)));

        let ci_low = est - t_crit * se;
        let ci_high = est + t_crit * se;

        coef_stats.insert(
            name.clone(),
            serde_json::json!({
                "estimate": clean_8(est),
                "standard_error": clean_8(se),
                "t_statistic": has_residual_variance.then_some(clean_8(t_val)),
                "p_value": has_residual_variance.then_some(clean_8(p_val)),
                "confidence_interval": {
                    "low": clean_8(ci_low),
                    "high": clean_8(ci_high),
                },
                "transformation": if j == 0 { "identity" } else { transformations.get(name).unwrap().as_str() },
            }),
        );
    }

    // Information criteria
    let llf = -(nobs as f64) / 2.0
        * ((2.0 * std::f64::consts::PI).ln() + 1.0 + (ssr / (nobs as f64)).ln());
    let aic = -2.0 * llf + 2.0 * (p as f64);
    let denominator_aicc = (nobs - p - 1) as f64;
    let aicc = if denominator_aicc > 0.0 {
        Some(aic + 2.0 * (p as f64) * ((p + 1) as f64) / denominator_aicc)
    } else {
        None
    };
    let bic = -2.0 * llf + (p as f64) * (nobs as f64).ln();

    let aicc_orig = match aicc {
        Some(ac) => log_jacobian_sum(dep_orig, &request.dependent_transformation)
            .ok()
            .map(|jac| clean_8(ac - 2.0 * jac)),
        None => None,
    };

    let fit_statistics = serde_json::json!({
        "root_mean_squared_error": clean_8((ssr / (nobs as f64)).sqrt()),
        "mean_absolute_error": clean_8(residuals_trans.iter().map(|&e| e.abs()).sum::<f64>() / (nobs as f64)),
        "residual_standard_error": clean_8((ssr / df_resid).sqrt()),
        "aic": clean_8(aic),
        "aicc": aicc.map(clean_8),
        "aicc_original_scale": aicc_orig,
        "bic": clean_8(bic),
    });

    let anova = serde_json::json!({
        "regression": {
            "degrees_of_freedom": df_model as usize,
            "sum_squares": clean_8(ess),
            "mean_square": clean_8(ess / df_model),
        },
        "residual": {
            "degrees_of_freedom": df_resid as usize,
            "sum_squares": clean_8(ssr),
            "mean_square": clean_8(mse),
        },
        "total": {
            "degrees_of_freedom": (nobs - 1),
            "sum_squares": clean_8(tss),
        },
        "f_statistic": has_residual_variance.then_some(clean_8(f_stat)),
        "p_value": has_residual_variance.then_some(clean_8(model_p_val)),
    });

    let influence = super::influence::measure(super::influence::Fit {
        columns: exog_cols,
        inverse: xtx_inv,
        residuals: residuals_trans,
        degrees_of_freedom: df_resid,
        mean_square_error: mse,
        has_residual_variance,
    });

    let element_ids = super::sanitation::element_ids(request.element_ids.as_ref(), nobs);
    let dep_trans = apply_transform(dep_orig, &request.dependent_transformation)?;
    let evidence = super::sanitation::ElementEvidence {
        ids: &element_ids,
        observed_original: dep_orig,
        fitted_original: &fitted_orig,
        observed_transformed: &dep_trans,
        fitted_transformed: fitted_trans,
        influence: &influence,
        has_residual_variance,
        screening,
    };

    // Diagnostics
    // 1. Homoscedasticity: Breusch-Pagan test
    // Regress e^2 on exog
    let e_sq: Vec<f64> = residuals_trans.iter().map(|&e| e * e).collect();
    let e_sq_mean: f64 = e_sq.iter().sum::<f64>() / (nobs as f64);
    let mut xty_bp = vec![0.0; p];
    for i in 0..p {
        for row in 0..nobs {
            xty_bp[i] += exog_cols[i][row] * e_sq[row];
        }
    }
    let mut beta_bp = vec![0.0; p];
    for i in 0..p {
        for j in 0..p {
            beta_bp[i] += xtx_inv[i][j] * xty_bp[j];
        }
    }
    let mut ssr_bp = 0.0;
    let mut tss_bp = 0.0;
    for row in 0..nobs {
        let mut y_hat_bp = 0.0;
        for j in 0..p {
            y_hat_bp += exog_cols[j][row] * beta_bp[j];
        }
        let res_bp = e_sq[row] - y_hat_bp;
        ssr_bp += res_bp * res_bp;
        tss_bp += (e_sq[row] - e_sq_mean) * (e_sq[row] - e_sq_mean);
    }
    let r2_bp = if tss_bp > 0.0 { (1.0 - ssr_bp / tss_bp).max(0.0) } else { 0.0 };
    let bp_stat = (nobs as f64) * r2_bp;
    let bp_p = chi2_pvalue(bp_stat, df_model);

    // Normality test: D'Agostino-Pearson K^2
    // Skewness b1, kurtosis b2
    let m2: f64 = residuals_trans.iter().map(|&e| e * e).sum::<f64>() / (nobs as f64);
    let m3: f64 = residuals_trans.iter().map(|&e| e * e * e).sum::<f64>() / (nobs as f64);
    let m4: f64 = residuals_trans.iter().map(|&e| e * e * e * e).sum::<f64>() / (nobs as f64);
    let g1 = if m2 > 0.0 { m3 / (m2.powf(1.5)) } else { 0.0 };
    let kurtosis = if m2 > 0.0 { m4 / (m2 * m2) } else { 0.0 };
    let n_f = nobs as f64;
    let normality_candidate =
        nobs >= 8 && has_residual_variance && m2.is_finite() && m3.is_finite() && m4.is_finite();
    let k2_stat =
        if normality_candidate { super::math::dagostino_pearson(n_f, g1, kurtosis) } else { 0.0 };
    let normality_available = normality_candidate && k2_stat.is_finite();
    let normal_p = chi2_pvalue(k2_stat, 2.0);

    // Multicollinearity (VIF)
    let mut vif_values = BTreeMap::new();
    // Máximo dos VIF; deixa de existir quando um deles fica indisponível.
    let mut max_vif = Some(1.0_f64);
    for (idx, var) in request.independent_variables.iter().enumerate() {
        let target_col = idx + 1;
        let mut sub_xtx = vec![vec![0.0; p - 1]; p - 1];
        let mut sub_xty = vec![0.0; p - 1];
        let mut sub_col_map = Vec::new();
        for col in 0..p {
            if col != target_col {
                sub_col_map.push(col);
            }
        }
        for i in 0..(p - 1) {
            for j in 0..(p - 1) {
                sub_xtx[i][j] = xtx[sub_col_map[i]][sub_col_map[j]];
            }
            sub_xty[i] = xtx[sub_col_map[i]][target_col];
        }
        let r2_j = solve_and_invert(&sub_xtx, &sub_xty).map(|(beta_sub, _)| {
            let mut pred_ss = 0.0;
            for i in 0..(p - 1) {
                pred_ss += beta_sub[i] * sub_xty[i];
            }
            let target_mean = exog_cols[target_col].iter().sum::<f64>() / n_f;
            let target_tss: f64 =
                exog_cols[target_col].iter().map(|&v| (v - target_mean) * (v - target_mean)).sum();
            let raw_r2 = if target_tss > 0.0 {
                (pred_ss - n_f * target_mean * target_mean) / target_tss
            } else {
                0.0
            };
            raw_r2.max(0.0)
        });
        let reading = match r2_j {
            Some(r2) if 1.0 - r2 > VIF_AUXILIARY_TOLERANCE => {
                let vif = 1.0 / (1.0 - r2);
                max_vif = max_vif.map(|max| max.max(vif));
                serde_json::json!({"value": clean_8(vif), "execution_status": "completed"})
            }
            _ => {
                max_vif = None;
                serde_json::json!({"value": null, "execution_status": "skipped",
                    "unavailable_reason": VIF_UNAVAILABLE})
            }
        };
        vif_values.insert(var.clone(), reading);
    }

    let mut diagnostics = BTreeMap::new();
    diagnostics.insert(
        "normality".to_string(),
        serde_json::json!({
            "name": "Normalidade dos resíduos",
            "statistic": normality_available.then_some(clean_8(k2_stat)),
            "p_value": normality_available.then_some(clean_8(normal_p)),
            "status": if !normality_available {"manual"} else if normal_p >= screening.diagnostic_alpha() { "met" } else { "warning" },
            "execution_status": if normality_available {"completed"} else {"skipped"},
            "message": if normality_available {"Teste D'Agostino-Pearson; análise gráfica conjunta e cautela para n < 20."} else {"Teste indisponível: exige ao menos oito observações e variância residual não nula."},
            "details": {
                "significance_level": screening.diagnostic_alpha(),
            }
        }),
    );
    diagnostics.insert(
        "homoscedasticity".to_string(),
        serde_json::json!({
            "name": "Homocedasticidade",
            "statistic": (has_residual_variance&&tss_bp>0.0).then_some(clean_8(bp_stat)),
            "p_value": (has_residual_variance&&tss_bp>0.0).then_some(clean_8(bp_p)),
            "status": if !has_residual_variance||tss_bp==0.0 {"manual"} else if bp_p >= screening.diagnostic_alpha() { "met" } else { "warning" },
            "execution_status": if has_residual_variance&&tss_bp>0.0 {"completed"} else {"skipped"},
            "message": "Teste de Breusch-Pagan sobre os resíduos do modelo; White não executado por este diagnóstico.",
            "details": {
                "tests": {
                    "breusch_pagan": {
                        "statistic": (has_residual_variance&&tss_bp>0.0).then_some(clean_8(bp_stat)),
                        "p_value": (has_residual_variance&&tss_bp>0.0).then_some(clean_8(bp_p)),
                        "execution_status": if has_residual_variance&&tss_bp>0.0 {"completed"} else {"skipped"},
                    }
                },
                "significance_level": screening.diagnostic_alpha(),
            }
        }),
    );
    let mut multicollinearity = serde_json::json!({
        "name": "Multicolinearidade",
        "statistic": max_vif.map(clean_8),
        // R² auxiliar unitário: a colinearidade é quase exata, acima de qualquer limite de VIF.
        "status": if max_vif.is_some_and(|vif| screening.acceptable_vif(vif)) { "met" } else { "warning" },
        "execution_status": "completed",
        "message": "Fator de inflação da variância por regressora.",
        "details": {
            "vif": vif_values,
            "vif_threshold": screening.vif_limit(),
        }
    });
    if max_vif.is_none() {
        multicollinearity["unavailable_reason"] = serde_json::json!(VIF_UNAVAILABLE);
    }
    diagnostics.insert("multicollinearity".to_string(), multicollinearity);
    let outliers =
        evidence.screen(&influence.studentized_internal, |value| screening.outlier(value));
    diagnostics.insert(
        "outliers".to_string(),
        serde_json::json!({
            "name": "Resíduos discrepantes",
            "statistic": outliers.statistic,
            "status": outliers.status,
            "execution_status": outliers.execution_status,
            "message": "Triagem por resíduo studentizado; exclusões exigem justificativa profissional.",
            "details": outliers.details(serde_json::json!({"threshold": screening.outlier_limit()})),
        }),
    );
    let influential =
        evidence.screen(&influence.cooks_distance, |value| screening.influential(value, nobs));
    diagnostics.insert(
        "influence".to_string(),
        serde_json::json!({
            "name": "Pontos influentes",
            "statistic": influential.statistic,
            "status": influential.status,
            "execution_status": influential.execution_status,
            "message": "Triagem por distância de Cook; influência não determina exclusão automática.",
            "details": influential.details(serde_json::json!({"threshold": clean_8(screening.influence_numerator() / n_f)})),
        }),
    );

    let all_vars = descriptive::published_variables(
        &request.dependent_variable,
        &request.independent_variables,
    );
    let descriptive = descriptive::descriptive_statistics(&request.rows, &all_vars);
    let freq_dist = descriptive::frequency_distributions(&request.rows, &all_vars);
    let corr_matrix =
        descriptive::correlation_matrix(&request.independent_variables, raw_columns, nobs);

    // Exame por elemento: tabela, séries gráficas e sugestões, todos pelo element_id.
    let observations = evidence.observations();
    let diagnostic_plots = evidence.plots();
    let sanitation_suggestions =
        evidence.suggestions(&super::sanitation::sample_hash(&element_ids, &request.rows));

    let projector = super::behavior::Projector::new(request, &estimation);
    // Legacy field: elasticity at the primary subject, or at the mean raw covariates.
    let elasticities: BTreeMap<String, Option<f64>> = super::behavior::elasticities_at(
        request,
        &projector,
        &super::behavior::primary_point(request, &estimation),
    )
    .1
    .into_iter()
    .map(|(key, reading)| (key, reading["value"].as_f64()))
    .collect();
    let model_behavior = super::behavior::describe(request, &projector);

    // Sample ranges
    let mut sample_ranges = BTreeMap::new();
    for (var, col) in raw_columns {
        let min_v = col.iter().copied().fold(f64::INFINITY, f64::min);
        let max_v = col.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        sample_ranges.insert(
            var.clone(),
            serde_json::json!({
                "minimum": clean_8(min_v),
                "maximum": clean_8(max_v),
            }),
        );
    }

    // Projections and compliance
    let profile_document = super::framing::profile(request)?;

    let support = super::support::Analyzer::new(request, &estimation);
    let complementary = request.diagnostics_contract.as_ref().and(effective_policy.as_ref());
    let white = complementary.map(|verified| {
        super::diagnostics::white(
            exog_cols,
            &names,
            residuals_trans,
            has_residual_variance,
            verified,
            &request.dependent_transformation,
        )
    });
    let retransformation_details = if let Some(reference) = &request.retransformation_contract {
        let method = request.retransformation_method.as_str();
        let pending = super::retransformation::pending(
            reference,
            method,
            super::retransformation::Heteroscedasticity {
                breusch_pagan: diagnostics["homoscedasticity"]["status"] == "warning",
                white: white
                    .as_ref()
                    .is_some_and(|test| test["conditional_hypothesis_result"] == "rejected"),
            },
        );
        let mut reasons = Vec::new();
        // The smearing does not assume normal errors, so their diagnosis is not its pending.
        let assumed: &[(&str, &str)] = if method == "smearing" {
            &[("homoscedasticity", "Variância constante")]
        } else {
            &[("normality", "Normalidade"), ("homoscedasticity", "Variância constante")]
        };
        for &(key, label) in assumed {
            if diagnostics[key]["execution_status"] != "completed"
                || diagnostics[key]["status"] != "met"
                || (key == "homoscedasticity" && pending.is_some())
            {
                reasons.push(format!("{label}: diagnóstico inconclusivo ou requer análise; a hipótese declarada precisa de revisão profissional."));
            }
        }
        serde_json::to_value(super::retransformation::describe(super::retransformation::Facts {
            contract: reference,
            method,
            scale: &request.dependent_transformation,
            assumptions: request.retransformation_assumptions.as_ref(),
            variance: mse,
            diagnostic_reasons: reasons,
            inverse_branch: estimation.inverse_branch,
            pending,
        }))
        .map_err(|reason| reason.to_string())?
    } else {
        serde_json::json!({"method":"inverse_function","estimand":"Inversa da estimativa da média condicional na escala transformada.",
            "requires_professional_review":request.dependent_transformation!="identity",
            "limitations":if request.dependent_transformation=="identity" {"Sem retransformação de Y."} else {"A inversão não assegura média condicional sem viés na escala original; avaliar distribuição dos erros e heterocedasticidade. Smearing e correções não implementadas permanecem recusados."}})
    };
    let project = |proj: &BTreeMap<String, f64>,
                   subject: Option<&str>|
     -> Result<serde_json::Value, String> {
        let mut projected = projector.estimate_with_intervals(proj)?;
        if request.retransformation_contract.is_some() {
            projected["retransformation_details"] = retransformation_details.clone();
        }
        super::framing::precision(&mut projected, &profile_document, request.confidence_level)?;
        super::framing::arbitration(&mut projected, &profile_document, request.confidence_level);
        super::framing::extrapolation(
            &mut projected,
            proj,
            request,
            &profile_document,
            |values| projector.point(values),
        )?;
        projected["support"] = support.analyze(proj, subject);
        Ok(projected)
    };
    let projection_val = request.projection.as_ref().map(|p| project(p, None)).transpose()?;
    let projections = request
        .projections
        .iter()
        .map(|subject| {
            let mut result = project(&subject.values, subject.subject_property_id.as_deref())?;
            result["subject_property_id"] = serde_json::json!(subject.subject_property_id);
            result["designation"] = serde_json::json!(subject.designation);
            Ok(result)
        })
        .collect::<Result<Vec<_>, String>>()?;

    let input_hash = crate::canonical::canonical_hash(&serde_json::to_value(request).unwrap())
        .expect("input_hash canonical sha256");

    let policy = effective_policy
        .as_ref()
        .map(super::policy::Policy::reference)
        .or_else(|| request.policy.clone())
        .unwrap_or_else(|| {
            serde_json::json!({
                "policyId": "statistical-policy",
                "policyVersion": "1.1.0",
                "policyHash": "8da8bf781eef6c8a74ecdf3676c8c5c7d81216bcbb9cf4d96ee3dc7d8b8686ea",
                "classification": "reference",
                "label": "Política estatística de referência — não normativa"
            })
        });
    if !has_residual_variance {
        diagnostics.insert("numeric_availability".into(),serde_json::json!({"execution_status":"completed","unavailable_reason":"Variância residual nula ou abaixo da resolução numérica.","fields":["f_statistic","model_p_value","p_values","studentized_residuals","confidence_intervals"]}));
    }
    let mut robust = super::robust::inference(super::robust::InferenceInput {
        joint_test: request.diagnostics_contract.is_some(),
        columns: exog_cols,
        inverse: xtx_inv,
        residuals: residuals_trans,
        leverage: &influence.leverage,
        beta,
        names: &names,
        critical_t: t_crit,
        available: has_residual_variance,
    });
    if let Some(policy) = &effective_policy {
        robust["referenceEstimator"] = serde_json::json!(policy.robust_reference());
    }

    if let Some((verified, white)) = complementary.zip(white) {
        let homoscedasticity = diagnostics.get_mut("homoscedasticity").expect("BP diagnostic");
        super::diagnostics::label_koenker(
            homoscedasticity,
            super::diagnostics::KoenkerFacts {
                parameters: p,
                observations: nobs,
                dependent_scale: &request.dependent_transformation,
                decided: (has_residual_variance && tss_bp > 0. && bp_p.is_finite()).then_some(bp_p),
            },
            verified,
        );
        homoscedasticity["details"]["tests"]["white"] = white;
    }
    diagnostics.insert(
        "autocorrelation".into(),
        match complementary {
            Some(verified) => super::diagnostics::autocorrelation(
                request,
                fitted_trans,
                residuals_trans,
                exog_cols,
                exog_cols,
                has_residual_variance,
                verified,
            ),
            None => super::framing::autocorrelation(
                request,
                &element_ids,
                fitted_trans,
                residuals_trans,
            ),
        },
    );
    if let Some(condition) = estimation.reciprocal_condition {
        diagnostics.insert("numerical_stability".into(), serde_json::json!({"execution_status":"completed","solver":"centered_scaled_column_pivoted_householder_qr","reciprocal_condition":condition,"contract":request.numerical_contract}));
    }
    let compliance = super::framing::compliance(
        request,
        &profile_document,
        &projections,
        &p_values,
        has_residual_variance.then_some(clean_8(model_p_val)),
        &robust,
    )?;
    let complement = super::complement::describe(&super::complement::ComplementInput {
        dependent: &request.dependent_variable,
        independents: &request.independent_variables,
        dependent_transformed: &apply_transform(dep_orig, &request.dependent_transformation)?,
        independents_transformed: &exog_cols[1..],
        residuals_transformed: residuals_trans,
        observed_original: dep_orig,
        fitted_original: &fitted_orig,
        residual_standard_error: mse.sqrt(),
        degrees_of_freedom: df_resid,
        has_residual_variance,
    });
    let mut result = RegressionResult {
        inference_scope: super::inference_scope::assess(request)?,
        inference_contract: request.inference_contract.clone(),
        diagnostics_contract: request.diagnostics_contract.clone(),
        policy_document: effective_policy.as_ref().map(|policy| policy.document.clone()),
        numerical_contract: request.numerical_contract.clone(),
        retransformation_contract: request.retransformation_contract.clone(),
        lognormal_interval_contract: request.lognormal_interval_contract.clone(),
        dependent_inverse_branch: estimation.inverse_branch,
        review_contract: request.review_contract.clone(),
        review_requirements: None,
        engine_version: if request.review_contract.is_some() {
            REVIEW_PRODUCER
        } else if request.numerical_contract.is_some() {
            RETRANSFORMATION_PRODUCER
        } else if request.diagnostics_contract.is_some() {
            DIAGNOSTICS_PRODUCER
        } else if request.inference_contract.is_some() {
            INFERENCE_PRODUCER
        } else {
            "2.7.0"
        }
        .to_string(),
        policy,
        input_hash,
        confidence_level: Some(request.confidence_level),
        confidence_percent: Some(clean_8(request.confidence_level * 100.0)),
        observation_count: nobs,
        degrees_of_freedom: df_resid,
        coefficients,
        standard_errors,
        p_values,
        r_squared: clean_8(r2),
        multiple_correlation_coefficient: clean_8(mult_corr),
        adjusted_r_squared: clean_8(r2adj),
        f_statistic: has_residual_variance.then_some(clean_8(f_stat)),
        model_p_value: has_residual_variance.then_some(clean_8(model_p_val)),
        fitted_values: fitted_orig.iter().map(|&v| clean_8(v)).collect(),
        residuals: residuals_orig.iter().map(|&v| clean_8(v)).collect(),
        diagnostics,
        dependent_transformation: request.dependent_transformation.clone(),
        retransformation_method: request.retransformation_method.clone(),
        retransformation_details: Some(retransformation_details),
        transformed_fitted_values: fitted_trans.iter().map(|&v| clean_8(v)).collect(),
        transformed_residuals: residuals_trans.iter().map(|&v| clean_8(v)).collect(),
        transformations: transformations.clone(),
        descriptive_statistics: descriptive,
        frequency_distributions: freq_dist,
        correlation_matrix: corr_matrix,
        partial_correlation_matrix: complement.partial_correlation_matrix,
        complementary_diagnostics: Some(complement.block),
        anova,
        coefficient_statistics: coef_stats,
        robust_inference: Some(robust),
        observations,
        sanitation_suggestions,
        diagnostic_plots,
        fit_statistics,
        elasticities,
        model_behavior: Some(model_behavior),
        sample_ranges,
        projection: projection_val,
        compliance: Some(compliance),
        projections,
    };
    if request.review_contract.is_some() {
        result.review_requirements =
            Some(super::review_requirements::build(&result, &profile_document)?);
    }
    Ok(result)
}
