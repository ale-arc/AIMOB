//! Deterministic model selection and multi-scale model search.
//!
//! Implements multi-scale search, combinatorial candidate enumeration,
//! Box & Cox original-scale criteria, Akaike weights, and deterministic hashing.

use serde::Serialize;
use serde_json::Value;
use std::{collections::BTreeMap, ops::ControlFlow};

use super::math::{betainc, invert_matrix};
use super::models::{
    ModelSearchRequest, ModelSearchResult, RankedModel, SearchConfiguration, SearchScaleBudget,
    VariableCandidate,
};
use super::search_table;
use super::transforms::{apply_transform, is_decreasing, is_supported_transform, log_jacobian_sum};

fn clean_10(v: f64) -> f64 {
    (v * 1e10).round() / 1e10
}

struct DependentScale {
    transform: String,
    values: Vec<f64>,
    log_jacobian: Option<f64>,
    unavailable_reason: Option<String>,
}

impl DependentScale {
    fn is_comparable(&self) -> bool {
        self.log_jacobian.is_some()
    }

    fn original_scale_criterion(&self, aicc: f64) -> Option<f64> {
        self.log_jacobian.map(|jac| clean_10(aicc - 2.0 * jac))
    }
}

/// Coefficient sign read on the original scale: a decreasing transform of Y or of the
/// regressor (1/x, 1/x², 1/√x) flips the direction of the effect.
pub fn original_scale_sign(coefficient: f64, dep_transform: &str, reg_transform: &str) -> f64 {
    let flips = is_decreasing(dep_transform) != is_decreasing(reg_transform);
    if flips { -coefficient } else { coefficient }
}

fn evidence_classification(delta_aicc: f64) -> String {
    if delta_aicc <= 1e-9 {
        "reference".to_string()
    } else if delta_aicc <= 2.0 {
        "competitive".to_string()
    } else if delta_aicc <= 7.0 {
        "limited".to_string()
    } else {
        "weak".to_string()
    }
}

fn compute_candidate_hash(
    dep_transform: &str,
    variables: &[VariableCandidate],
    aicc: f64,
    coefficients: &BTreeMap<String, f64>,
    aicc_orig: Option<f64>,
) -> String {
    let mut payload = serde_json::Map::new();
    payload
        .insert("aicc".to_string(), serde_json::Number::from_f64(clean_10(aicc)).unwrap().into());
    payload.insert(
        "aicc_original_scale".to_string(),
        match aicc_orig {
            Some(val) => serde_json::Number::from_f64(clean_10(val)).unwrap().into(),
            None => Value::Null,
        },
    );

    let mut coef_map = serde_json::Map::new();
    for (k, v) in coefficients {
        coef_map.insert(k.clone(), serde_json::Number::from_f64(clean_10(*v)).unwrap().into());
    }
    payload.insert("coefficients".to_string(), Value::Object(coef_map));
    payload.insert("dependent_transform".to_string(), Value::String(dep_transform.to_string()));

    let vars_vec: Vec<Value> = variables
        .iter()
        .map(|v| {
            let mut obj = serde_json::Map::new();
            obj.insert("key".to_string(), Value::String(v.key.clone()));
            obj.insert("transform".to_string(), Value::String(v.transform.clone()));
            Value::Object(obj)
        })
        .collect();
    payload.insert("variables".to_string(), Value::Array(vars_vec));

    let canonical = crate::canonical::canonical_json(&Value::Object(payload))
        .expect("canonical JSON for candidate hash");
    crate::canonical::sha256_hex(canonical.as_bytes())
}

fn combinations<T: Clone>(items: &[T], k: usize) -> Vec<Vec<T>> {
    if k == 0 {
        return vec![vec![]];
    }
    if items.len() < k {
        return vec![];
    }
    let mut result = Vec::new();
    let head = items[0].clone();
    let tail = &items[1..];
    for mut comb in combinations(tail, k - 1) {
        comb.insert(0, head.clone());
        result.push(comb);
    }
    for comb in combinations(tail, k) {
        result.push(comb);
    }
    result
}

fn cartesian_product<T: Clone>(lists: &[Vec<T>]) -> Vec<Vec<T>> {
    if lists.is_empty() {
        return vec![vec![]];
    }
    let mut result = Vec::new();
    let head = &lists[0];
    let tail_product = cartesian_product(&lists[1..]);
    for h in head {
        for tail in &tail_product {
            let mut combined = vec![h.clone()];
            combined.extend_from_slice(tail);
            result.push(combined);
        }
    }
    result
}

/// Criteria that may order and cut the table; only the AICc compares scales of Y.
pub const RANKING_CRITERIA: &[&str] = &["aicc", "adjusted_r_squared", "f_statistic"];

fn searched_scales(request: &ModelSearchRequest) -> Vec<String> {
    if !request.dependent_transformations.is_empty() {
        request.dependent_transformations.clone()
    } else {
        vec![request.dependent_transformation.clone()]
    }
}

fn dependent_values(request: &ModelSearchRequest) -> Result<Vec<f64>, String> {
    request
        .rows
        .iter()
        .map(|r| {
            r.get(&request.dependent_variable).copied().ok_or_else(|| {
                format!("Variável dependente '{}' ausente em linha.", request.dependent_variable)
            })
        })
        .collect()
}

/// Y on each searched scale, with the Jacobian that brings its likelihood back to Y.
fn dependent_scales(request: &ModelSearchRequest) -> Result<Vec<DependentScale>, String> {
    let dep_raw = dependent_values(request)?;
    let mut scales = Vec::new();
    for t in &searched_scales(request) {
        let values = apply_transform(&dep_raw, t)?;
        let (log_jac, unavail) = match log_jacobian_sum(&dep_raw, t) {
            Ok(v) => (Some(v), None),
            Err(e) => (None, Some(e)),
        };
        scales.push(DependentScale {
            transform: t.clone(),
            values,
            log_jacobian: log_jac,
            unavailable_reason: unavail,
        });
    }
    if scales.len() > 1 && !scales.iter().all(DependentScale::is_comparable) {
        let incomp: Vec<_> =
            scales.iter().filter(|s| !s.is_comparable()).map(|s| s.transform.as_str()).collect();
        return Err(format!(
            "A busca entre escalas de Y exige verossimilhança corrigida em todas elas; a amostra não admite o jacobiano de: {}.",
            incomp.join(", ")
        ));
    }
    Ok(scales)
}

/// Refuses, before any work is queued, a search whose answer would not be honest: unknown
/// transformation or criterion, incomparable scales, a scale without budget, an empty table.
pub fn validate(request: &ModelSearchRequest) -> Result<(), String> {
    if request.rows.len() < 4 {
        return Err("A busca de modelos exige ao menos 4 observações.".to_string());
    }
    let scales = searched_scales(request);
    let choices =
        request.transforms_by_variable.values().chain(std::iter::once(&request.transforms));
    if let Some(unknown) =
        scales.iter().chain(choices.flatten()).find(|t| !is_supported_transform(t))
    {
        return Err(format!("Transformação não suportada: {unknown}."));
    }
    let criterion = request.ranking_criterion.as_deref().unwrap_or("aicc");
    if !RANKING_CRITERIA.contains(&criterion) {
        return Err(format!(
            "Critério de ordenação desconhecido: {criterion}. Use AICc, R² ajustado ou F."
        ));
    }
    if criterion != "aicc" && scales.len() > 1 {
        return Err(
            "R² ajustado e F só ordenam candidatos de uma escala de Y; entre escalas, use o AICc na escala original."
                .into(),
        );
    }
    if request.budget < scales.len() {
        return Err(format!(
            "Orçamento de {} ajustes não alcança um candidato por escala de Y ({} escalas).",
            request.budget,
            scales.len()
        ));
    }
    if request.result_limit == 0 {
        return Err("O tamanho da mesa deve ser ao menos 1.".into());
    }
    if request.maximum_variables == 0 {
        return Err("O máximo de regressoras deve ser ao menos 1.".into());
    }
    search_table::validate(request.table_contract.as_ref())?;
    dependent_scales(request).map(|_| ())
}

/// Progress of a running search: candidates started so far out of those the budget will reach.
/// `planned` is fixed for the whole search and `evaluated` never decreases.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchProgress {
    pub evaluated: usize,
    pub planned: usize,
}

/// Consulted before the search starts and before each candidate; `Break` stops it with no result.
/// The engine knows neither threads nor clocks: whoever observes decides when to stop.
pub type SearchObserver<'a> = &'a dyn Fn(SearchProgress) -> ControlFlow<()>;

/// Why an observed search ended without a result.
#[derive(Debug, PartialEq, Eq)]
pub enum SearchStop {
    /// The request cannot be searched; the message is the engine's reason.
    Refused(String),
    /// The observer asked to stop; nothing partial is returned.
    Cancelled,
}

impl From<String> for SearchStop {
    fn from(reason: String) -> Self {
        Self::Refused(reason)
    }
}

/// Unobserved search: the historical entry point, byte for byte the same result.
pub fn search_linear_models(request: &ModelSearchRequest) -> Result<ModelSearchResult, String> {
    search_linear_models_observed(request, &|_| ControlFlow::Continue(())).map_err(
        |stop| match stop {
            SearchStop::Refused(reason) => reason,
            SearchStop::Cancelled => "Busca de modelos cancelada.".into(),
        },
    )
}

#[allow(clippy::needless_range_loop)]
pub fn search_linear_models_observed(
    request: &ModelSearchRequest,
    observer: SearchObserver<'_>,
) -> Result<ModelSearchResult, SearchStop> {
    validate(request)?;
    let nobs = request.rows.len();
    let searched_scales = searched_scales(request);
    let scales = dependent_scales(request)?;
    let dep_raw = dependent_values(request)?;
    let comparable = scales.iter().all(|s| s.is_comparable());
    let criterion = request.ranking_criterion.as_deref().unwrap_or("aicc");

    let ranking_metric = if criterion != "aicc" {
        criterion.to_string()
    } else if comparable && scales.len() > 1 {
        "aicc_original_scale".to_string()
    } else {
        "aicc".to_string()
    };

    let mut transform_choices: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for var in &request.candidate_variables {
        let choices = request
            .transforms_by_variable
            .get(var)
            .cloned()
            .unwrap_or_else(|| request.transforms.clone());
        transform_choices.insert(var.clone(), choices);
    }

    // Compute total candidates
    let mut total_candidates = 0;
    for k in 1..=request.maximum_variables.min(request.candidate_variables.len()) {
        let combs = combinations(&request.candidate_variables, k);
        for vars in &combs {
            let mut num_transforms = 1;
            for v in vars {
                num_transforms *= transform_choices.get(v).map(|c| c.len()).unwrap_or(1);
            }
            total_candidates += num_transforms;
        }
    }
    total_candidates *= scales.len();

    // Budget shares per scale
    let scale_count = scales.len();
    let base_budget = request.budget / scale_count;
    let remainder = request.budget % scale_count;
    let budget_shares: Vec<usize> =
        (0..scale_count).map(|idx| base_budget + if idx < remainder { 1 } else { 0 }).collect();
    let per_scale_candidates = total_candidates / scale_count;
    let planned: usize = budget_shares.iter().map(|&share| share.min(per_scale_candidates)).sum();
    let observe = |evaluated: usize| match observer(SearchProgress { evaluated, planned }) {
        ControlFlow::Continue(()) => Ok(()),
        ControlFlow::Break(()) => Err(SearchStop::Cancelled),
    };
    observe(0)?;

    // Precompute raw columns
    let mut raw_cols: BTreeMap<String, Vec<f64>> = BTreeMap::new();
    for var in &request.candidate_variables {
        let col: Vec<f64> = request.rows.iter().map(|r| *r.get(var).unwrap_or(&0.0)).collect();
        raw_cols.insert(var.clone(), col);
    }

    let mut evaluated = 0;
    let mut skipped_invalid_domain = 0;
    let mut skipped_singular = 0;
    let mut rejected_by_sign = 0;

    struct RawAccepted {
        crit: f64,
        neg_r2: f64,
        scale_transform: String,
        variables: Vec<String>,
        transforms: Vec<String>,
        aicc: f64,
        aicc_orig: Option<f64>,
        r2adj: f64,
        f_stat: f64,
        max_p: f64,
        mod_p: f64,
        intercept: f64,
        coefficients: BTreeMap<String, f64>,
    }

    let mut raw_accepted: Vec<RawAccepted> = Vec::new();

    for (scale_idx, scale) in scales.iter().enumerate() {
        let share = budget_shares[scale_idx];
        let mut spent = 0;

        let dependent = &scale.values;
        let y_sum: f64 = dependent.iter().sum();
        let y_sq: f64 = dependent.iter().map(|&v| v * v).sum();
        let tss = y_sq - (y_sum * y_sum) / (nobs as f64);

        'cand_loop: for k in 1..=request.maximum_variables.min(request.candidate_variables.len()) {
            let var_combs = combinations(&request.candidate_variables, k);
            for vars in var_combs {
                let choice_lists: Vec<Vec<String>> =
                    vars.iter().map(|v| transform_choices.get(v).unwrap().clone()).collect();
                let trans_products = cartesian_product(&choice_lists);

                for trans in trans_products {
                    if spent >= share {
                        break 'cand_loop;
                    }
                    spent += 1;
                    evaluated += 1;
                    observe(evaluated)?;

                    // Build design matrix X: column 0 is constant 1.0, columns 1..=k are transformed vars
                    let p = k + 1;
                    // O AICc exige n - p - 1 > 0; com mais termos que observações a subtração em
                    // usize estouraria, então o candidato é pulado como sem graus de liberdade.
                    let Some(denominator) = nobs.checked_sub(p + 1).filter(|&d| d > 0) else {
                        skipped_singular += 1;
                        continue;
                    };
                    let denominator = denominator as f64;
                    let df_resid = (nobs - p) as f64;
                    let df_model = k as f64;

                    let mut x_cols = vec![vec![1.0; nobs]];
                    let mut domain_ok = true;
                    for (var, t) in vars.iter().zip(trans.iter()) {
                        let raw = raw_cols.get(var).unwrap();
                        match apply_transform(raw, t) {
                            Ok(transformed) => {
                                if transformed.iter().any(|&v| !v.is_finite()) {
                                    domain_ok = false;
                                    break;
                                }
                                x_cols.push(transformed);
                            }
                            Err(_) => {
                                domain_ok = false;
                                break;
                            }
                        }
                    }

                    if !domain_ok {
                        skipped_invalid_domain += 1;
                        continue;
                    }

                    // Compute XtX and Xty
                    let mut xtx = vec![vec![0.0; p]; p];
                    let mut xty = vec![0.0; p];
                    for i in 0..p {
                        for j in 0..p {
                            let mut sum = 0.0;
                            for row in 0..nobs {
                                sum += x_cols[i][row] * x_cols[j][row];
                            }
                            xtx[i][j] = sum;
                        }
                        let mut sum = 0.0;
                        for row in 0..nobs {
                            sum += x_cols[i][row] * dependent[row];
                        }
                        xty[i] = sum;
                    }

                    // Invert XtX
                    let xtx_inv = match invert_matrix(&xtx) {
                        Some(inv) => inv,
                        None => {
                            skipped_singular += 1;
                            continue;
                        }
                    };

                    // Compute beta = XtX_inv * Xty
                    let mut beta = vec![0.0; p];
                    for i in 0..p {
                        for j in 0..p {
                            beta[i] += xtx_inv[i][j] * xty[j];
                        }
                    }

                    // SSR = y_sq - beta . xty
                    let mut beta_dot_xty = 0.0;
                    for i in 0..p {
                        beta_dot_xty += beta[i] * xty[i];
                    }
                    let ssr = y_sq - beta_dot_xty;

                    if ssr <= 0.0 || !ssr.is_finite() {
                        skipped_singular += 1;
                        continue;
                    }

                    let ess = (tss - ssr).max(0.0);
                    let f_stat = (ess / df_model) / (ssr / df_resid);
                    if !f_stat.is_finite() || f_stat < 0.0 {
                        skipped_singular += 1;
                        continue;
                    }

                    let mod_p = betainc(
                        0.5 * df_resid,
                        0.5 * df_model,
                        df_resid / (df_resid + df_model * f_stat),
                    );
                    if !mod_p.is_finite() {
                        skipped_singular += 1;
                        continue;
                    }

                    let r2adj = if tss > 0.0 {
                        1.0 - (ssr / df_resid) / (tss / ((nobs - 1) as f64))
                    } else {
                        0.0
                    };

                    // Parameter variances and p-values
                    let mse = ssr / df_resid;
                    let mut max_p = 0.0_f64;
                    for j in 1..p {
                        let var_b = (mse * xtx_inv[j][j]).max(0.0);
                        let bse = var_b.sqrt();
                        let t_val = if bse > 0.0 { beta[j] / bse } else { 0.0 };
                        let p_val =
                            betainc(0.5 * df_resid, 0.5, df_resid / (df_resid + t_val * t_val));
                        if p_val > max_p {
                            max_p = p_val;
                        }
                    }

                    let llf = -(nobs as f64) / 2.0
                        * ((2.0 * std::f64::consts::PI).ln() + 1.0 + (ssr / (nobs as f64)).ln());
                    let aic = -2.0 * llf + 2.0 * (p as f64);
                    let aicc = clean_10(aic + 2.0 * (p as f64) * ((p + 1) as f64) / denominator);

                    let mut coefficients = BTreeMap::new();
                    for (pos, var) in vars.iter().enumerate() {
                        coefficients.insert(var.clone(), clean_10(beta[pos + 1]));
                    }

                    // Expected signs check
                    let mut incoherent = false;
                    for (var, expected) in &request.expected_signs {
                        if let Some(&coef) = coefficients.get(var) {
                            let reg_t = trans[vars.iter().position(|v| v == var).unwrap()].as_str();
                            // Under the table contract the sign is read over the samples, and
                            // an unavailable sign (non-monotone there) is kept, not refused.
                            let s = if request.table_contract.is_some() {
                                match search_table::original_scale_sign(
                                    coef,
                                    &scale.transform,
                                    &dep_raw,
                                    reg_t,
                                    &raw_cols[var],
                                ) {
                                    Ok(s) => s,
                                    Err(_) => continue,
                                }
                            } else {
                                original_scale_sign(coef, &scale.transform, reg_t)
                            };
                            if expected == "positive" && s <= 0.0 {
                                incoherent = true;
                                break;
                            }
                            if expected == "negative" && s >= 0.0 {
                                incoherent = true;
                                break;
                            }
                        }
                    }

                    if incoherent {
                        rejected_by_sign += 1;
                        continue;
                    }

                    let aicc_orig = scale.original_scale_criterion(aicc);
                    let crit = if ranking_metric == "aicc_original_scale" {
                        match aicc_orig {
                            Some(c) => c,
                            None => continue,
                        }
                    } else {
                        aicc
                    };

                    raw_accepted.push(RawAccepted {
                        crit,
                        neg_r2: -clean_10(r2adj),
                        scale_transform: scale.transform.clone(),
                        variables: vars.clone(),
                        transforms: trans,
                        aicc,
                        aicc_orig,
                        r2adj: clean_10(r2adj),
                        f_stat: clean_10(f_stat),
                        max_p: clean_10(max_p),
                        mod_p: clean_10(mod_p),
                        intercept: clean_10(beta[0]),
                        coefficients,
                    });
                }
            }
        }
    }

    // Order by the declared criterion; the AICc (then R²adj) breaks ties and, under the AICc
    // itself, keeps the historical order (crit, neg_r2).
    let order = |item: &RawAccepted| match criterion {
        "adjusted_r_squared" => -item.r2adj,
        "f_statistic" => -item.f_stat,
        _ => item.crit,
    };
    let compare = |a: f64, b: f64| a.partial_cmp(&b).unwrap_or(std::cmp::Ordering::Equal);
    raw_accepted.sort_by(|a, b| {
        compare(order(a), order(b))
            .then_with(|| compare(a.crit, b.crit))
            .then_with(|| compare(a.neg_r2, b.neg_r2))
    });

    let mut best_candidates = Vec::new();
    if !raw_accepted.is_empty() {
        // ΔAICc and Akaike weights stay on the AICc of every accepted candidate.
        let best_crit = if criterion == "aicc" {
            raw_accepted[0].crit
        } else {
            raw_accepted.iter().map(|item| item.crit).fold(f64::INFINITY, f64::min)
        };
        let rel_likes: Vec<f64> =
            raw_accepted.iter().map(|item| (-0.5 * (item.crit - best_crit)).exp()).collect();
        let like_total: f64 = rel_likes.iter().sum();

        let top_count = raw_accepted.len().min(request.result_limit);
        for rank_idx in 0..top_count {
            let item = &raw_accepted[rank_idx];
            let rel_like = rel_likes[rank_idx];
            let delta_aicc = clean_10(item.crit - best_crit);
            let akaike_weight = clean_10(rel_like / like_total);
            let ev_class = evidence_classification(delta_aicc);

            let cand_vars: Vec<VariableCandidate> = item
                .variables
                .iter()
                .zip(item.transforms.iter())
                .map(|(v, t)| VariableCandidate { key: v.clone(), transform: t.clone() })
                .collect();

            let cand_hash = compute_candidate_hash(
                &item.scale_transform,
                &cand_vars,
                item.aicc,
                &item.coefficients,
                item.aicc_orig,
            );

            best_candidates.push(RankedModel {
                rank: rank_idx + 1,
                dependent_transform: item.scale_transform.clone(),
                variables: cand_vars,
                aicc: item.aicc,
                aicc_original_scale: item.aicc_orig,
                delta_aicc,
                akaike_weight,
                evidence_classification: ev_class,
                adjusted_r_squared: item.r2adj,
                f_statistic: item.f_stat,
                maximum_regressor_p_value: item.max_p,
                model_p_value: item.mod_p,
                global_significance_at_5_percent: item.mod_p <= 0.05,
                regressors_significant_at_10_percent: item.max_p <= 0.10,
                coefficients: item.coefficients.clone(),
                candidate_hash: cand_hash,
                intercept: search_table::Intercept::publish(
                    request.table_contract.as_ref(),
                    item.intercept,
                ),
                original_scale_signs: request.table_contract.as_ref().map(|_| {
                    item.variables
                        .iter()
                        .zip(&item.transforms)
                        .map(|(var, transform)| {
                            let sign = search_table::original_scale_sign(
                                item.coefficients[var],
                                &item.scale_transform,
                                &dep_raw,
                                transform,
                                &raw_cols[var],
                            );
                            let expected = request.expected_signs.get(var).map(String::as_str);
                            (var.clone(), search_table::SignReading::read(&sign, expected))
                        })
                        .collect()
                }),
                projections: request.table_contract.as_ref().map(|_| {
                    search_table::project(
                        request,
                        &item.scale_transform,
                        &item.variables,
                        &item.transforms,
                    )
                }),
            });
        }
    }

    let mut unavail_reasons = BTreeMap::new();
    for scale in &scales {
        if let Some(reason) = &scale.unavailable_reason {
            unavail_reasons.insert("candidates.aicc_original_scale".to_string(), reason.clone());
        }
    }

    let profile = request.profile.clone().unwrap_or_else(|| {
        serde_json::json!({
            "profileId": "NBR14653-2",
            "profileVersion": "2011.v3",
            "profileHash": "4a62141b2ef1bf230c98fcd34a30befa11c9d83972adb3a8f12c5a216e46ed83",
            "classification": "official",
            "label": "ABNT NBR 14653-2:2011"
        })
    });

    Ok(ModelSearchResult {
        engine_version: request
            .table_contract
            .as_ref()
            .map_or("2.7.0", search_table::producer)
            .to_string(),
        profile,
        dependent_transform: request.dependent_transformation.clone(),
        dependent_transforms: searched_scales,
        ranking_metric,
        search_configuration: Some(SearchConfiguration {
            dependent_variable: request.dependent_variable.clone(),
            candidate_variables: request.candidate_variables.clone(),
            transforms_by_variable: transform_choices,
            maximum_variables: request.maximum_variables.min(request.candidate_variables.len()),
            result_limit: request.result_limit,
            observation_count: nobs,
            expected_signs: request.expected_signs.clone(),
            scale_budgets: scales
                .iter()
                .zip(budget_shares)
                .map(|(scale, budget)| SearchScaleBudget {
                    transform: scale.transform.clone(),
                    budget,
                })
                .collect(),
        }),
        unavailable_reasons: unavail_reasons,
        budget: request.budget,
        total_candidates,
        evaluated_candidates: evaluated,
        accepted_candidates: raw_accepted.len(),
        skipped_invalid_domain,
        skipped_singular,
        rejected_by_sign,
        truncated: evaluated < total_candidates,
        candidates: best_candidates,
        table_contract: request.table_contract.clone(),
    })
}
