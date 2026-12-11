//! Conditional complementary mathematics; declarations never establish qualification.
use super::{RegressionRequest, inference_scope, least_squares, policy::Policy};
use crate::canonical::canonical_hash;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Contract {
    pub version: String,
    pub sha256: String,
}
const HISTORICAL_PROTOCOL: &str =
    include_str!("../../../../protocols/urban-linear-diagnostics/1.0.0.json");
const CURRENT_PROTOCOL: &str =
    include_str!("../../../../protocols/urban-linear-diagnostics/1.1.0.json");
fn protocol() -> Value {
    serde_json::from_str(CURRENT_PROTOCOL).expect("diagnostics protocol")
}
fn sealed(version: &str, text: &str) -> Contract {
    Contract {
        version: version.into(),
        sha256: canonical_hash(&serde_json::from_str::<Value>(text).expect("diagnostics protocol"))
            .expect("canonical diagnostics protocol"),
    }
}
/// Current contract: the Breusch-Godfrey LM(1) is a qualified inferential test in an admitted
/// serial scope, established by the reference campaign that the protocol names.
pub fn contract() -> Contract {
    sealed("1.1.0", CURRENT_PROTOCOL)
}
/// Contract of results sealed before the qualification; they keep the BG candidate only and are
/// recognized and replayed as they were, never recomputed or renamed.
pub fn historical_contract() -> Contract {
    sealed("1.0.0", HISTORICAL_PROTOCOL)
}
/// Whether the sealed contract publishes the Breusch-Godfrey LM(1) as a qualified test.
fn qualifies_serial(reference: Option<&Contract>) -> bool {
    reference.is_some_and(|reference| *reference == contract())
}
pub fn validate(reference: Option<&Contract>, inference: bool) -> Result<(), String> {
    if let Some(reference) = reference {
        if *reference != contract() && *reference != historical_contract() {
            return Err("Contrato de diagnósticos com versão ou hash divergente.".into());
        }
        if !inference {
            return Err("Diagnósticos complementares exigem o contrato de inferência.".into());
        }
    }
    Ok(())
}

/// Admits a request into the complementary leaf: sealed contract, inference contract and the
/// reserved `intercept` label, which would otherwise hide an explanatory restriction.
pub fn admit(request: &RegressionRequest) -> Result<(), String> {
    validate(request.diagnostics_contract.as_ref(), request.inference_contract.is_some())?;
    if request.diagnostics_contract.is_some()
        && request.independent_variables.iter().any(|key| key == "intercept")
    {
        return Err(
            "A chave intercept é reservada ao parâmetro constante no contrato de diagnósticos."
                .into(),
        );
    }
    Ok(())
}

pub fn autocorrelation(
    request: &RegressionRequest,
    fitted: &[f64],
    residuals: &[f64],
    columns: &[Vec<f64>],
    graph_columns: &[Vec<f64>],
    available: bool,
    policy: &Policy,
) -> Value {
    let serial = inference_scope::serial(
        request.serial_scope.as_ref(),
        request.element_ids.as_deref(),
        residuals.len(),
    );
    let mut fitted_order: Vec<_> = (0..fitted.len()).collect();
    fitted_order.sort_by(|a, b| {
        fitted[*a].total_cmp(&fitted[*b]).then_with(|| {
            request
                .element_ids
                .as_ref()
                .map(|ids| ids[*a].cmp(&ids[*b]))
                .unwrap_or_else(|| a.cmp(b))
        })
    });
    let unique_keys = request.serial_scope.as_ref().is_some_and(|scope| {
        let mut positions: Vec<_> = scope.positions.values().copied().collect();
        positions.sort_by(f64::total_cmp);
        positions.iter().all(|v| v.is_finite())
            && positions.windows(2).all(|pair| pair[0] != pair[1])
    });
    let index: BTreeMap<_, _> = request
        .element_ids
        .as_ref()
        .map(|ids| ids.iter().enumerate().map(|(i, id)| (id.as_str(), i)).collect())
        .unwrap_or_default();
    let serial_order: Option<Vec<_>> = (unique_keys
        && serial.ordered_element_ids.len() == residuals.len())
    .then(|| {
        serial
            .ordered_element_ids
            .iter()
            .map(|id| index.get(id.as_str()).copied())
            .collect::<Option<Vec<_>>>()
    })
    .flatten();
    let (order, ordering) = serial_order
        .as_ref()
        .map(|order| (order.as_slice(), "declared_serial_key"))
        .unwrap_or((&fitted_order, "fitted_values_ascending"));
    let points = |order: &[usize]| {
        order.iter().enumerate().map(|(rank,i)| json!({"position":i+1,"order_position":rank+1,"element_id":request.element_ids.as_ref().and_then(|ids|ids.get(*i)),"fitted":fitted[*i],"residual":residuals[*i]})).collect::<Vec<_>>()
    };
    let regressor_graphs: BTreeMap<_,_> = request.independent_variables.iter().enumerate().map(|(column,variable)| {
        let values=&graph_columns[column+1];
        let mut order:Vec<_>=(0..values.len()).collect();
        order.sort_by(|a,b|values[*a].total_cmp(&values[*b]).then_with(||request.element_ids.as_ref().map(|ids|ids[*a].cmp(&ids[*b])).unwrap_or_else(||a.cmp(b))));
        let transformation=request.transformations.get(variable).map(String::as_str).unwrap_or("identity");
        let unit=request.variable_definitions.iter().find(|definition|definition["key"].as_str()==Some(variable)).and_then(|definition|definition["unit"].as_str());
        let rows:Vec<_>=order.iter().enumerate().map(|(rank,i)|json!({"position":i+1,"order_position":rank+1,"element_id":request.element_ids.as_ref().and_then(|ids|ids.get(*i)),"x":values[*i],"fitted":fitted[*i],"residual":residuals[*i]})).collect();
        (variable.clone(),json!({"ordering":"regressor_values_ascending","transformation":transformation,"declared_unit":unit,"dependent_scale":request.dependent_transformation,"points":rows}))
    }).collect();
    let scale = residuals.iter().copied().map(f64::abs).fold(0., f64::max);
    let normalized: Vec<_> = residuals.iter().map(|value| value / scale).collect();
    let denominator = least_squares::sum(normalized.iter().map(|value| value * value));
    let statistic = (available
        && residuals.len() >= 2
        && scale.is_finite()
        && scale > 0.
        && denominator.is_finite()
        && denominator > 0.)
        .then(|| {
            least_squares::sum(
                order.windows(2).map(|pair| (normalized[pair[1]] - normalized[pair[0]]).powi(2)),
            ) / denominator
        })
        .filter(|value| value.is_finite());
    let minimum = policy.value("autocorrelationScreening", "noAlertMinimum");
    let maximum = policy.value("autocorrelationScreening", "noAlertMaximum");
    let screening = statistic
        .map(|value| if minimum <= value && value <= maximum { "no_alert" } else { "alert" });
    let inferential_reason = "Valor-p DW indisponível: cálculo bilateral qualificado não estabelecido; estatística apenas descritiva.";
    let mathematical_reason = statistic.is_none().then_some(
        "DW descritivo exige resíduos finitos, variância não nula e ao menos dois elementos.",
    );
    let ordered_ids: Vec<_> =
        order.iter().map(|i| request.element_ids.as_ref().and_then(|ids| ids.get(*i))).collect();
    let dw = json!({"method":"durbin_watson_descriptive","statistic":statistic,"p_value":null,"execution_status":if statistic.is_some(){"completed"}else{"skipped"},"unavailable_reason":mathematical_reason,
      "ordering":ordering,"ordered_element_ids":ordered_ids,"dependent_scale":request.dependent_transformation,
      "screening_status":screening,"screening_minimum":minimum,"screening_maximum":maximum,"screening_operator":"minimum <= d <= maximum",
      "classification":"descriptive","qualification":"not_established_by_calculation","inferential_execution_status":"skipped","inferential_unavailable_reason":inferential_reason,
      "sources":["https://www.statsmodels.org/v0.14.6/generated/statsmodels.stats.stattools.durbin_watson.html"],"policy":policy.reference()});
    let qualified = qualifies_serial(request.diagnostics_contract.as_ref());
    let bg = breusch_godfrey(
        &serial,
        serial_order.as_deref(),
        columns,
        &normalized,
        Serial { available, qualified },
        policy,
    );
    let message = if qualified {
        "A evidência gráfica, a triagem descritiva e o julgamento profissional conservam identidades próprias; só o Breusch-Godfrey LM(1) em escopo serial admitido é teste inferencial qualificado."
    } else {
        "A evidência gráfica, a triagem descritiva e o julgamento profissional conservam identidades próprias; declaração não qualifica inferência."
    };
    json!({"name":"Autocorrelação residual","statistic":statistic,"p_value":null,"status":"manual","execution_status":"skipped","unavailable_reason":inferential_reason,
      "message":message,
      "details":{"reference_id":"NBR2-A.2.1.4","ordering":"fitted_values_ascending","declared_ordering":request.autocorrelation_ordering,
        "dependent_scale":request.dependent_transformation,"ordered_residuals":points(&fitted_order),"regressor_ordered_residuals":regressor_graphs,"serial_ordered_residuals":serial_order.as_ref().map(|order|points(order)),"serial_scope":serial,"tests":{"durbin_watson":dw,"breusch_godfrey":bg}}})
}

/// Facts of the fit and contract that decide what the Breusch-Godfrey publishes.
struct Serial {
    /// Residual variance is available.
    available: bool,
    /// The sealed contract qualifies the test (1.1.0); 1.0.0 keeps the candidate only.
    qualified: bool,
}

fn breusch_godfrey(
    serial: &inference_scope::SerialEvidence,
    order: Option<&[usize]>,
    columns: &[Vec<f64>],
    residuals: &[f64],
    Serial { available, qualified }: Serial,
    policy: &Policy,
) -> Value {
    let n = residuals.len();
    let expected_rank = columns.len() + 1;
    let calculation = || -> Result<(f64, f64), String> {
        if serial.status != inference_scope::SerialStatus::AdmittedScope {
            return Err(serial
                .reason
                .clone()
                .unwrap_or_else(|| "Escopo serial não admitido.".into()));
        }
        if !available || residuals.iter().any(|value| !value.is_finite()) {
            return Err("Variância residual nula ou resíduos não finitos.".into());
        }
        let order = order.ok_or("Ordem serial não reconstruída por identificadores.")?;
        if n <= expected_rank {
            return Err("Graus de liberdade insuficientes na auxiliar BG.".into());
        }
        let ordered_residuals: Vec<_> = order.iter().map(|i| residuals[*i]).collect();
        let mut auxiliary: Vec<Vec<_>> =
            columns[1..].iter().map(|column| order.iter().map(|i| column[*i]).collect()).collect();
        let mut lag = vec![0.];
        lag.extend_from_slice(&ordered_residuals[..n - 1]);
        auxiliary.push(lag);
        let fit = least_squares::fit(&auxiliary, &ordered_residuals)
            .map_err(|reason| reason.to_string())?;
        let statistic = lm_statistic(n, &fit)?;
        let p_value = super::math::chi2_pvalue(statistic, 1.);
        if !p_value.is_finite() || !(0. ..=1.).contains(&p_value) {
            return Err(if qualified {
                "Valor-p BG não computável."
            } else {
                "Valor-p candidato BG não computável."
            }
            .into());
        }
        Ok((statistic, p_value))
    };
    let outcome = calculation();
    let (statistic, p_value) =
        outcome.as_ref().map(|(stat, pv)| (Some(*stat), Some(*pv))).unwrap_or((None, None));
    let alpha = policy.serial_alpha();
    if qualified {
        let completed = outcome.is_ok();
        let reason = outcome.err();
        return json!({"method":"breusch_godfrey_lm","lag":1,"initial_fill":0,"statistic":statistic,"p_value":p_value,
          "execution_status":if completed{"completed"}else{"skipped"},"unavailable_reason":reason,
          "auxiliary_observations":n,"expected_auxiliary_rank":expected_rank,"auxiliary_rank":statistic.map(|_|expected_rank),"auxiliary_residual_df":statistic.map(|_|n-expected_rank),
          "degrees_of_freedom":1,"distribution":"chi_square","approximation":"asymptotic","classification":"inferential","qualification":"established_by_reference_campaign",
          "inferential_execution_status":if completed{"completed"}else{"skipped"},"inferential_unavailable_reason":reason,
          "significance_level":alpha,"policy_target":"breusch_godfrey_lm_1","comparison":"p_value < alpha","conditional_hypothesis_result":p_value.map(|pv|if pv<alpha{"rejected"}else{"not_rejected"}),
          "hypothesis":"Ausência de autocorrelação serial de primeira ordem sob os pressupostos do modelo e erro declarados; não rejeição não comprova independência.",
          "ordered_element_ids":serial.ordered_element_ids,"policy":policy.reference(),
          "sources":["https://search.r-project.org/CRAN/refmans/lmtest/html/bgtest.html","https://www.statsmodels.org/v0.14.6/_modules/statsmodels/stats/diagnostic.html"]});
    }
    json!({"method":"breusch_godfrey_lm","lag":1,"initial_fill":0,"statistic":statistic,"candidate_p_value":p_value,"p_value":null,
      "execution_status":if outcome.is_ok(){"completed"}else{"skipped"},"unavailable_reason":outcome.err(),
      "auxiliary_observations":n,"expected_auxiliary_rank":expected_rank,"auxiliary_rank":statistic.map(|_|expected_rank),"auxiliary_residual_df":statistic.map(|_|n-expected_rank),
      "degrees_of_freedom":1,"distribution":"chi_square","approximation":"asymptotic","classification":"conditional_mathematical","qualification":"not_established_by_declaration",
      "inferential_execution_status":"skipped","inferential_unavailable_reason":"Escopo declarado não estabelece qualificação inferencial independente do protocolo serial.",
      "significance_level":alpha,"policy_target":"breusch_godfrey_lm_1","comparison":"candidate_p_value < alpha","conditional_hypothesis_result":p_value.map(|pv|if pv<alpha{"rejected"}else{"not_rejected"}),
      "hypothesis":"Ausência de autocorrelação serial de primeira ordem sob os pressupostos do modelo e erro declarados.",
      "ordered_element_ids":serial.ordered_element_ids,"policy":policy.reference(),
      "sources":["https://search.r-project.org/CRAN/refmans/lmtest/html/bgtest.html","https://www.statsmodels.org/v0.14.6/_modules/statsmodels/stats/diagnostic.html"]})
}

pub(super) fn lm_statistic(n: usize, fit: &least_squares::Fit) -> Result<f64, String> {
    let r2 = 1. - fit.sse / fit.tss;
    let tolerance = 64. * f64::EPSILON * n as f64;
    if !r2.is_finite() || r2 < -tolerance || r2 > 1. + tolerance {
        return Err("R² auxiliar excedeu o domínio numérico.".into());
    }
    // Only roundoff at the mathematical endpoints is normalized; material invalidity is refused.
    Ok(n as f64 * r2.clamp(0., 1.))
}

/// Facts of the fixed fit's studentized Breusch-Pagan (Koenker) auxiliary.
pub struct KoenkerFacts<'a> {
    pub parameters: usize,
    pub observations: usize,
    pub dependent_scale: &'a str,
    /// Candidate p-value when the auxiliary was computable.
    pub decided: Option<f64>,
}

/// Names the existing nR² auxiliary as the studentized Koenker variant and freezes its protocol.
pub fn label_koenker(homoscedasticity: &mut Value, facts: KoenkerFacts<'_>, policy: &Policy) {
    let alpha = policy.diagnostic_alpha();
    let koenker = &mut homoscedasticity["details"]["tests"]["breusch_pagan"];
    for (key, value) in [
        ("method", json!("breusch_pagan_lm")),
        ("variant", json!("studentized_koenker")),
        ("distribution", json!("chi_square")),
        ("approximation", json!("asymptotic")),
        ("classification", json!("conditional_mathematical")),
        ("qualification", json!("not_established_by_calculation")),
        ("degrees_of_freedom", json!(facts.parameters - 1)),
        ("auxiliary_rank", json!(facts.parameters)),
        ("auxiliary_observations", json!(facts.observations)),
        ("auxiliary_residual_df", json!(facts.observations - facts.parameters)),
        ("dependent_scale", json!(facts.dependent_scale)),
        ("significance_level", json!(alpha)),
        ("comparison", json!("p_value < alpha")),
        (
            "hypothesis",
            json!(
                "Variância dos erros não relacionada aos regressores da auxiliar sob os pressupostos pertinentes; não rejeição não comprova variância constante."
            ),
        ),
        (
            "conditional_hypothesis_result",
            json!(facts.decided.map(|p| if p < alpha { "rejected" } else { "not_rejected" })),
        ),
        ("policy", policy.reference()),
        (
            "sources",
            json!([
                "https://www.statsmodels.org/v0.14.6/generated/statsmodels.stats.diagnostic.het_breuschpagan.html"
            ]),
        ),
    ] {
        koenker[key] = value;
    }
    homoscedasticity["message"] = json!(
        "BP studentizado/Koenker e White são evidências complementares condicionais; não rejeição não comprova homocedasticidade."
    );
}

pub fn white(
    columns: &[Vec<f64>],
    names: &[String],
    residuals: &[f64],
    available: bool,
    policy: &Policy,
    dependent_scale: &str,
) -> Value {
    let n = residuals.len();
    let k = columns.len() - 1;
    let terms_count = 1 + k + k * (k + 1) / 2;
    // Both protocol versions declare the same computational guards.
    let protocol = protocol();
    let maximum_terms = protocol["maximumWhiteTerms"].as_u64().expect("terms guard") as usize;
    let maximum_cells = protocol["maximumAuxiliaryCells"].as_u64().expect("cells guard") as usize;
    let mut assessed_rank = None;
    let mut assessed_terms = None;
    let mut calculation = || -> Result<(f64, f64, usize, Vec<String>), String> {
        if !available {
            return Err("Variância residual nula ou abaixo da resolução numérica.".into());
        }
        if terms_count > maximum_terms
            || terms_count.checked_mul(n).is_none_or(|cells| cells > maximum_cells)
        {
            return Err("Limite computacional declarado da auxiliar White excedido.".into());
        }
        let scale = residuals.iter().copied().map(f64::abs).fold(0., f64::max);
        let squared: Vec<_> = residuals.iter().map(|value| (value / scale).powi(2)).collect();
        let maximum = squared.iter().copied().fold(0., f64::max);
        let minimum = squared.iter().copied().fold(f64::INFINITY, f64::min);
        if maximum - minimum <= 16. * f64::EPSILON * n as f64 * maximum {
            return Err(
                "Variação dos resíduos quadrados nula ou abaixo da resolução numérica.".into()
            );
        }
        let mut auxiliary = columns[1..].to_vec();
        let mut terms = names[1..].to_vec();
        for i in 1..columns.len() {
            for j in i..columns.len() {
                auxiliary.push(columns[i].iter().zip(&columns[j]).map(|(a, b)| a * b).collect());
                terms.push(if i == j {
                    format!("square({})", names[i])
                } else {
                    format!("{} * {}", names[i], names[j])
                });
            }
        }
        let selected = independent_columns(&auxiliary)?;
        let rank = selected.len() + 1;
        assessed_rank = Some(rank);
        let mut effective_terms = vec!["intercept".into()];
        effective_terms.extend(selected.iter().map(|i| terms[*i].clone()));
        assessed_terms = Some(effective_terms.clone());
        if rank <= 1 {
            return Err("Auxiliar White sem restrições independentes além do intercepto.".into());
        }
        if n <= rank {
            return Err("Auxiliar White saturada ou sem graus de liberdade residuais.".into());
        }
        let auxiliary: Vec<_> = selected.iter().map(|i| auxiliary[*i].clone()).collect();
        let fit = least_squares::fit(&auxiliary, &squared).map_err(|reason| reason.to_string())?;
        let statistic = lm_statistic(n, &fit)?;
        let p_value = super::math::chi2_pvalue(statistic, (rank - 1) as f64);
        if !p_value.is_finite() || !(0. ..=1.).contains(&p_value) {
            return Err("Valor-p White não computável.".into());
        }
        Ok((statistic, p_value, rank, effective_terms))
    };
    let outcome = calculation();
    let (statistic, p_value, rank, terms) = outcome
        .as_ref()
        .map(|(stat, pv, rank, terms)| (Some(*stat), Some(*pv), Some(*rank), Some(terms.clone())))
        .unwrap_or((None, None, assessed_rank, assessed_terms));
    let alpha = policy.diagnostic_alpha();
    json!({"method":"white_lm","statistic":statistic,"p_value":p_value,"execution_status":if outcome.is_ok(){"completed"}else{"skipped"},"unavailable_reason":outcome.err(),
      "auxiliary_observations":n,"raw_terms_count":terms_count,"auxiliary_rank":rank,"degrees_of_freedom":rank.map(|rank|rank-1),"auxiliary_residual_df":rank.and_then(|rank|n.checked_sub(rank)),
      "effective_terms":terms,"term_scale":"transformed_regressors_of_the_declared_fit","dependent_scale":dependent_scale,"rank_solver":"centered_scaled_column_pivoted_householder_qr","distribution":"chi_square","approximation":"asymptotic","classification":"conditional_mathematical","qualification":"not_established_by_calculation",
      "hypothesis":"Variância dos erros não relacionada aos regressores, quadrados e interações da auxiliar sob os pressupostos pertinentes.",
      "significance_level":alpha,"comparison":"p_value < alpha","conditional_hypothesis_result":p_value.map(|pv|if pv<alpha{"rejected"}else{"not_rejected"}),"policy":policy.reference(),
      "maximum_raw_terms":maximum_terms,"maximum_auxiliary_cells":maximum_cells,"sources":["https://www.statsmodels.org/v0.14.6/_modules/statsmodels/stats/diagnostic.html"]})
}

/// Select a basis for the centered auxiliary space; the intercept is retained separately.
/// Householder column pivoting uses the same relative rank criterion as the full-rank solver.
fn independent_columns(columns: &[Vec<f64>]) -> Result<Vec<usize>, String> {
    let n = columns.first().map_or(0, Vec::len);
    let mut matrix = Vec::new();
    let mut permutation = Vec::new();
    for (index, column) in columns.iter().enumerate() {
        if column.len() != n || column.iter().any(|value| !value.is_finite()) {
            return Err("Termo auxiliar não finito ou desalinhado.".into());
        }
        let average = least_squares::mean(column).map_err(|reason| reason.to_string())?;
        let centered: Vec<_> = column.iter().map(|value| value - average).collect();
        let scale = centered.iter().copied().map(f64::abs).fold(0., f64::max);
        let magnitude = column.iter().copied().map(f64::abs).fold(0., f64::max);
        if scale <= 16. * f64::EPSILON * n as f64 * magnitude {
            continue;
        }
        if !scale.is_finite() {
            return Err("Escala auxiliar não representável.".into());
        }
        matrix.push(centered.iter().map(|value| value / scale).collect::<Vec<_>>());
        permutation.push(index);
    }
    let norm = |column: &[f64]| least_squares::sum(column.iter().map(|value| value * value)).sqrt();
    let initial_norm = matrix.iter().map(|column| norm(column)).fold(0., f64::max);
    let tolerance = f64::EPSILON * n.max(columns.len() + 1) as f64 * initial_norm;
    let mut rank = 0;
    for k in 0..n.min(matrix.len()) {
        let pivot = (k..matrix.len())
            .max_by(|a, b| norm(&matrix[*a][k..]).total_cmp(&norm(&matrix[*b][k..])))
            .expect("pivot");
        let length = norm(&matrix[pivot][k..]);
        if !length.is_finite() {
            return Err("Posto auxiliar excedeu a resolução numérica.".into());
        }
        if length <= tolerance {
            break;
        }
        matrix.swap(k, pivot);
        permutation.swap(k, pivot);
        let alpha = if matrix[k][k] >= 0. { -length } else { length };
        let mut reflector = matrix[k][k..].to_vec();
        reflector[0] -= alpha;
        let reflector_norm = norm(&reflector);
        if !reflector_norm.is_finite() || reflector_norm == 0. {
            return Err("Refletor auxiliar não representável.".into());
        }
        for value in &mut reflector {
            *value /= reflector_norm;
        }
        for column in matrix.iter_mut().skip(k + 1) {
            let projection =
                2. * least_squares::sum(reflector.iter().zip(&column[k..]).map(|(a, b)| a * b));
            for (offset, value) in reflector.iter().enumerate() {
                column[k + offset] -= projection * value;
            }
        }
        rank += 1;
    }
    permutation.truncate(rank);
    Ok(permutation)
}

pub(crate) fn verify_wire(wire: &Value) -> Result<(), String> {
    let auto = &wire["diagnostics"]["autocorrelation"];
    let dw = &auto["details"]["tests"]["durbin_watson"];
    let bg = &auto["details"]["tests"]["breusch_godfrey"];
    let qualified = serde_json::from_value::<Contract>(wire["diagnostics_contract"].clone())
        .is_ok_and(|reference| qualifies_serial(Some(&reference)));
    let bg_protocol =
        if qualified { verify_qualified_bg(wire, bg) } else { verify_candidate_bg(bg) };
    if auto["execution_status"] != "skipped"
        || auto["status"] != "manual"
        || !auto["p_value"].is_null()
        || dw["method"] != "durbin_watson_descriptive"
        || !dw["p_value"].is_null()
        || dw["classification"] != "descriptive"
        || dw["qualification"] != "not_established_by_calculation"
        || bg["method"] != "breusch_godfrey_lm"
        || bg["lag"] != 1
        || bg["initial_fill"] != 0
        || !bg_protocol
    {
        return Err(
            "Diagnóstico serial promoveu matemática candidata ou perdeu seu protocolo congelado."
                .into(),
        );
    }
    let tests = &wire["diagnostics"]["homoscedasticity"]["details"]["tests"];
    let white = &tests["white"];
    if tests["breusch_pagan"]["variant"] != "studentized_koenker"
        || white["method"] != "white_lm"
        || white["classification"] != "conditional_mathematical"
        || white["qualification"] != "not_established_by_calculation"
    {
        return Err("Variantes ou qualificação dos diagnósticos de variância divergentes.".into());
    }
    if white["execution_status"] == "completed" {
        let rank = white["auxiliary_rank"].as_u64().ok_or("White sem posto efetivo.")?;
        let n = wire["observation_count"].as_u64().ok_or("Amostra ausente.")?;
        if rank <= 1
            || rank >= n
            || white["degrees_of_freedom"] != rank - 1
            || white["auxiliary_residual_df"] != n - rank
        {
            return Err("Posto ou graus de liberdade da auxiliar White divergentes.".into());
        }
    }
    for kind in ["HC0", "HC1", "HC2", "HC3"] {
        let joint = &wire["robust_inference"]["estimators"][kind]["jointTest"];
        if joint["method"] != "wald_f"
            || joint["distribution"] != "F"
            || joint["classification"] != "conditional_mathematical"
            || joint["qualification"] != "not_established_by_calculation"
        {
            return Err("Leitura global robusta sem protocolo ou com qualificação indevida.".into());
        }
    }
    Ok(())
}

/// Contract 1.0.0: the BG stays a conditional candidate without an inferential p-value.
fn verify_candidate_bg(bg: &Value) -> bool {
    bg["p_value"].is_null()
        && bg["classification"] == "conditional_mathematical"
        && bg["qualification"] == "not_established_by_declaration"
}

/// Contract 1.1.0: the qualified BG publishes its p-value only in the admitted serial scope,
/// with the decision against the serial alpha; elsewhere it keeps the reason and no p-value.
fn verify_qualified_bg(wire: &Value, bg: &Value) -> bool {
    let protocol = bg["classification"] == "inferential"
        && bg["qualification"] == "established_by_reference_campaign"
        && bg.get("candidate_p_value").is_none();
    if bg["execution_status"] != "completed" {
        return protocol
            && bg["p_value"].is_null()
            && bg["conditional_hypothesis_result"].is_null()
            && bg["inferential_execution_status"] == "skipped"
            && bg["unavailable_reason"].as_str().is_some_and(|reason| !reason.is_empty());
    }
    let admitted = wire["diagnostics"]["autocorrelation"]["details"]["serial_scope"]["status"]
        == "admitted_scope";
    let decided = match (bg["p_value"].as_f64(), bg["significance_level"].as_f64()) {
        (Some(p), Some(alpha)) if p.is_finite() && (0. ..=1.).contains(&p) => {
            bg["conditional_hypothesis_result"]
                == if p < alpha { "rejected" } else { "not_rejected" }
        }
        _ => false,
    };
    protocol && admitted && decided && bg["inferential_execution_status"] == "completed"
}
