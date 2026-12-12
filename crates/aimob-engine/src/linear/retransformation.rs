//! Estimands, admissible inverse branches and qualified original-scale projections.
use super::transforms::{InverseBranch, invert_on_branch};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Contract {
    pub version: String,
    pub sha256: String,
}
/// Current contract: adds the Duan smearing and the `run.retransformation` pending entry.
pub fn contract() -> Contract {
    Contract {
        version: "1.1.0".into(),
        sha256: crate::canonical::sha256_hex(include_bytes!(
            "../../../../protocols/y-retransformation/1.1.0.json"
        )),
    }
}
/// Contract of executions sealed before the smearing; they keep its semantics and wording.
pub fn historical_contract() -> Contract {
    Contract {
        version: "1.0.0".into(),
        sha256: crate::canonical::sha256_hex(include_bytes!(
            "../../../../protocols/y-retransformation/1.0.0.json"
        )),
    }
}
/// Whether the estimator exists in the referenced contract. Without a reference only the simple
/// inverse does; an unknown reference is refused.
pub fn admit(reference: Option<&Contract>, method: &str) -> Result<Method, String> {
    let current = reference.is_some_and(|reference| *reference == contract());
    if !current && reference.is_some_and(|reference| *reference != historical_contract()) {
        return Err("Versão ou hash de retransformação divergente.".into());
    }
    match method {
        "inverse_function" => Ok(Method::InverseFunction),
        "lognormal_mean" if reference.is_some() => Ok(Method::LognormalMean),
        "smearing" if current => Ok(Method::Smearing),
        _ => Err(
            "Este motor não implementa o estimador de retransformação solicitado nesse contrato."
                .into(),
        ),
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Method {
    InverseFunction,
    LognormalMean,
    Smearing,
}
impl Method {
    pub fn key(&self) -> &'static str {
        match self {
            Self::InverseFunction => "inverse_function",
            Self::LognormalMean => "lognormal_mean",
            Self::Smearing => "smearing",
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Assumptions {
    /// Only the lognormal mean assumes normal errors; the smearing refuses the declaration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub normal_error_justification: Option<String>,
    pub constant_variance_justification: String,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Configuration {
    pub method: Method,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assumptions: Option<Assumptions>,
}
fn justified(text: &str) -> bool {
    (10..=4000).contains(&text.chars().filter(|c| !c.is_whitespace()).count())
}
impl Configuration {
    pub fn validate(&self, scale: &str) -> Result<(), String> {
        match self.method {
            Method::InverseFunction if self.assumptions.is_some() => {
                Err("A inversa simples não declara pressupostos dos erros.".into())
            }
            Method::InverseFunction => Ok(()),
            Method::LognormalMean => self.validate_lognormal_mean(scale),
            Method::Smearing => self.validate_smearing(scale),
        }
    }
    fn validate_lognormal_mean(&self, scale: &str) -> Result<(), String> {
        const MISSING: &str = "Declare e justifique normalidade e variância constante dos erros condicionais para a média lognormal.";
        if !matches!(scale, "log" | "log10") {
            return Err("Média lognormal admite somente Y em log ou log10.".into());
        }
        let assumptions = self.assumptions.as_ref().ok_or(MISSING)?;
        let normal = assumptions.normal_error_justification.as_ref().ok_or(MISSING)?;
        if !justified(normal) || !justified(&assumptions.constant_variance_justification) {
            return Err("Cada pressuposto da média lognormal exige justificativa entre 10 e 4000 caracteres.".into());
        }
        Ok(())
    }
    fn validate_smearing(&self, scale: &str) -> Result<(), String> {
        if scale == "identity" {
            return Err("O smearing de Duan exige Y transformada; sem transformação, a estimativa já é a média condicional.".into());
        }
        let assumptions = self.assumptions.as_ref().ok_or(
            "Declare e justifique a variância constante dos erros para o smearing de Duan.",
        )?;
        if assumptions.normal_error_justification.is_some() {
            return Err("O smearing de Duan não supõe normalidade dos erros; justifique só a variância constante.".into());
        }
        if !justified(&assumptions.constant_variance_justification) {
            return Err("A variância constante no smearing de Duan exige justificativa entre 10 e 4000 caracteres.".into());
        }
        Ok(())
    }
}
pub fn validate(
    reference: Option<&Contract>,
    method: &str,
    assumptions: Option<&Assumptions>,
    scale: &str,
) -> Result<(), String> {
    let method = admit(reference, method)?;
    Configuration { method, assumptions: assumptions.cloned() }.validate(scale)
}
pub fn branch(values: &[f64], scale: &str) -> Result<Option<InverseBranch>, String> {
    // Among the offline transformations only Y² and 1/Y² have two real inverse branches.
    if !matches!(scale, "square" | "inverse_square") {
        return Ok(None);
    }
    single_sign(values, scale)
}
/// Branch that the declared estimator needs. 1/Y is one-to-one, but a smearing average over both
/// sides of its pole at zero has no meaning, so the sample fixes the side.
pub fn branch_for(
    method: &str,
    values: &[f64],
    scale: &str,
) -> Result<Option<InverseBranch>, String> {
    if method == "smearing" && scale == "inverse" {
        single_sign(values, scale)
    } else {
        branch(values, scale)
    }
}
fn single_sign(values: &[f64], scale: &str) -> Result<Option<InverseBranch>, String> {
    if !values.is_empty() && values.iter().all(|value| value.is_finite() && *value >= 0.) {
        Ok(Some(InverseBranch::Positive))
    } else if !values.is_empty() && values.iter().all(|value| value.is_finite() && *value <= 0.) {
        Ok(Some(InverseBranch::Negative))
    } else {
        Err(format!(
            "A inversão de Y em '{scale}' exige amostra de sinal único; ramo misto não identificável."
        ))
    }
}
pub fn point(
    mean: f64,
    variance: f64,
    scale: &str,
    method: &str,
    branch: Option<InverseBranch>,
    modern: bool,
) -> Result<f64, String> {
    if !matches!(method, "inverse_function" | "lognormal_mean") {
        return Err("Estimador de retransformação não implementado.".into());
    }
    if modern && matches!(scale, "square" | "inverse_square") && branch.is_none() {
        return Err("A inversão exige ramo explícito identificado na amostra.".into());
    }
    if modern && scale == "sqrt" && mean < 0. {
        return Err(
            "Predição na escala raiz é negativa e não pertence ao domínio da inversa.".into()
        );
    }
    if method == "inverse_function" {
        let estimate = invert_on_branch(&[mean], scale, branch)?[0];
        if modern && matches!(scale, "log" | "log10") && estimate <= 0. {
            return Err("Inversa logarítmica excedeu a resolução numérica.".into());
        }
        return Ok(estimate);
    }
    if !matches!(scale, "log" | "log10") || !variance.is_finite() || variance < 0. {
        return Err("Escala ou variância inválida para média lognormal.".into());
    }
    let a = if scale == "log10" { std::f64::consts::LN_10 } else { 1. };
    let estimate = (a * mean + a * a * variance / 2.).exp();
    if !estimate.is_finite() || estimate <= 0. {
        return Err("Média lognormal excedeu a resolução numérica.".into());
    }
    Ok(estimate)
}
/// Duan (1983) smearing: the mean of Y on the original scale as the average of g⁻¹(μ̂ + eᵢ) over
/// every residual of the fit on the transformed scale.
pub struct Smearing<'a> {
    pub residuals: &'a [f64],
    pub element_ids: Option<&'a Vec<String>>,
    pub scale: &'a str,
    pub branch: Option<InverseBranch>,
}
impl Smearing<'_> {
    /// Average over the residuals of `value(z, g⁻¹(z))`, with z = μ̂ + eᵢ. A single z outside the
    /// domain of the inverse refuses the whole average: no residual is dropped.
    pub fn average(&self, mean: f64, value: impl Fn(f64, f64) -> f64) -> Result<f64, String> {
        let mut sum = 0.;
        for (index, residual) in self.residuals.iter().enumerate() {
            let z = mean + residual;
            let y = self.invert(z).map_err(|reason| self.refusal(mean, z, index, &reason))?;
            sum += value(z, y);
        }
        Ok(sum / self.residuals.len() as f64)
    }
    pub fn point(&self, mean: f64) -> Result<f64, String> {
        let estimate = self.average(mean, |_, y| y)?;
        if !estimate.is_finite() {
            return Err(format!(
                "Smearing de Duan com μ̂ = {} excedeu a resolução numérica.",
                decimal(mean)
            ));
        }
        Ok(estimate)
    }
    fn invert(&self, z: f64) -> Result<f64, String> {
        let crosses_pole = self.scale == "inverse"
            && match self.branch {
                Some(InverseBranch::Positive) => z <= 0.,
                Some(InverseBranch::Negative) => z >= 0.,
                None => true,
            };
        if crosses_pole {
            return Err("O ponto não está do mesmo lado de zero que a amostra.".into());
        }
        point(z, 0., self.scale, "inverse_function", self.branch, true)
    }
    fn refusal(&self, mean: f64, z: f64, index: usize, reason: &str) -> String {
        let element = super::sanitation::element_ids(self.element_ids, self.residuals.len())
            .swap_remove(index);
        format!(
            "Smearing de Duan recusado: com μ̂ = {}, o resíduo do elemento {element} leva μ̂ + e a {}, fora do domínio da inversa de Y, e nenhum resíduo é descartado. {reason}",
            decimal(mean),
            decimal(z)
        )
    }
}
fn decimal(value: f64) -> String {
    format!("{value:.6}").replace('.', ",")
}
pub fn derivative(
    mean: f64,
    variance: f64,
    scale: &str,
    method: &str,
    branch: Option<InverseBranch>,
) -> Result<f64, String> {
    if method == "inverse_function" {
        point(mean, variance, scale, method, branch, true)?;
        return super::transforms::inverse_derivative(mean, scale, branch);
    }
    let a = if scale == "log10" { std::f64::consts::LN_10 } else { 1. };
    let derivative = a * point(mean, variance, scale, method, branch, true)?;
    if !derivative.is_finite() || derivative == 0. {
        return Err("Derivada da média lognormal fora da resolução numérica.".into());
    }
    Ok(derivative)
}
pub fn interval(
    lower: f64,
    upper: f64,
    scale: &str,
    branch: Option<InverseBranch>,
) -> Result<(f64, f64), String> {
    if matches!(scale, "square" | "inverse_square") && branch.is_none() {
        return Err("Intervalo de inversão exige ramo explícito.".into());
    }
    let (low, high) = super::transforms::invert_interval(lower, upper, scale, branch)?;
    if matches!(scale, "log" | "log10") && low <= 0. {
        return Err("Intervalo logarítmico fora da resolução numérica.".into());
    }
    Ok((low, high))
}
pub fn confidence_unavailable_reason(method: &str) -> Option<&'static str> {
    match method {
        "lognormal_mean" => Some(
            "IC da média lognormal indisponível: incerteza da variância estimada não qualificada por um IC do parâmetro transformado.",
        ),
        "smearing" => Some(
            "IC da média por smearing de Duan indisponível: incerteza da distribuição dos resíduos não qualificada por um IC do parâmetro transformado.",
        ),
        _ => None,
    }
}
/// Engine alert that reaches the report as a professional judgement (ADR 0024).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pending {
    pub key: String,
    pub status: String,
    pub evidence: Vec<String>,
    pub reason: String,
}
/// Tests of constant variance that rejected it; a test that did not run does not reject.
#[derive(Clone, Copy, Debug, Default)]
pub struct Heteroscedasticity {
    pub breusch_pagan: bool,
    pub white: bool,
}
/// `run.retransformation`: a mean estimator that assumes constant variance over residuals whose
/// constant variance was rejected. Executions under 1.0.0 never published it.
pub fn pending(
    reference: &Contract,
    method: &str,
    rejected: Heteroscedasticity,
) -> Option<Pending> {
    let tests = match (rejected.breusch_pagan, rejected.white) {
        (true, true) => "Breusch-Pagan e White rejeitam",
        (true, false) => "Breusch-Pagan rejeita",
        (false, true) => "White rejeita",
        (false, false) => return None,
    };
    let estimator = match method {
        "lognormal_mean" => "a média lognormal",
        "smearing" => "o smearing de Duan",
        _ => return None,
    };
    (*reference == contract()).then(|| Pending {
        key: "run.retransformation".into(),
        status: "manual".into(),
        evidence: vec!["diagnostic:retransformation:heteroscedastic".into()],
        reason: format!(
            "Retransformação sob heterocedasticidade: {tests} a variância constante dos resíduos, que {estimator} supõe. A correção heterocedástica da média (Manning, 1998) não está implementada; a adoção exige justificativa profissional."
        ),
    })
}
/// Assumptions of the estimator that their diagnosis does not support. The smearing does not assume
/// normal errors, so their diagnosis does not qualify it.
pub fn unmet_assumptions(
    method: &str,
    diagnostics: &BTreeMap<String, serde_json::Value>,
    pending: Option<&Pending>,
) -> Vec<String> {
    let met = |key: &str| {
        diagnostics[key]["execution_status"] == "completed" && diagnostics[key]["status"] == "met"
    };
    let mut unmet = Vec::new();
    if method != "smearing" && !met("normality") {
        unmet.push("Normalidade");
    }
    if pending.is_some() || !met("homoscedasticity") {
        unmet.push("Variância constante");
    }
    unmet
        .into_iter()
        .map(|label| format!("{label}: diagnóstico inconclusivo ou requer análise; a hipótese declarada precisa de revisão profissional."))
        .collect()
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemoryLine {
    pub label: String,
    pub text: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Description {
    pub contract: Contract,
    pub method: String,
    pub dependent_scale: String,
    pub estimand: String,
    pub formula: String,
    pub requires_professional_review: bool,
    pub limitations: Vec<String>,
    pub confidence_interval_label: String,
    pub prediction_interval_label: String,
    pub qualification_status: String,
    pub qualification_reasons: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub assumptions: Option<Assumptions>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub variance_estimate: Option<f64>,
    pub memory: Vec<MemoryLine>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inverse_branch: Option<InverseBranch>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pending: Option<Pending>,
}
/// Facts of one execution that its frozen description transcribes.
pub struct Facts<'a> {
    pub contract: &'a Contract,
    pub method: &'a str,
    pub scale: &'a str,
    pub assumptions: Option<&'a Assumptions>,
    pub variance: f64,
    pub diagnostic_reasons: Vec<String>,
    pub inverse_branch: Option<InverseBranch>,
    pub pending: Option<Pending>,
}
pub fn describe(facts: Facts<'_>) -> Description {
    let Facts {
        contract: reference,
        method,
        scale,
        assumptions,
        variance,
        diagnostic_reasons,
        inverse_branch,
        pending,
    } = facts;
    let mean = method == "lognormal_mean";
    let smearing = method == "smearing";
    let estimand = if mean {
        "Média aritmética condicional sob modelo lognormal declarado (estimador plug-in)."
    } else if smearing {
        "Média condicional de Y por smearing de Duan."
    } else if scale == "identity" {
        "Média condicional de Y estimada pelo modelo linear."
    } else {
        "Inversa da estimativa da média condicional na escala transformada; sem rótulo universal de média, mediana ou moda de Y."
    };
    let formula = if mean {
        if scale == "log10" {
            "exp(ln(10) × μ̂ + ln(10)² × s² / 2), s² = SSE/(n−p)"
        } else {
            "exp(μ̂ + s² / 2), s² = SSE/(n−p)"
        }
    } else if smearing {
        "(1/n) Σ g⁻¹(μ̂ + eᵢ), eᵢ = resíduos do ajuste na escala transformada"
    } else {
        "g⁻¹(μ̂), μ̂ = estimativa de E[g(Y) | X]"
    };
    let confidence_label = if mean {
        "IC da média condicional lognormal"
    } else if smearing {
        "IC da média condicional por smearing"
    } else if scale == "identity" {
        "IC da média condicional de Y"
    } else {
        "IC da inversa do parâmetro médio transformado"
    };
    let prediction_label = "Intervalo de predição de uma observação individual de Y";
    let mut limitations=vec!["Intervalos clássicos pressupõem erros normais com variância constante e especificação adequada; diagnósticos não comprovam esses pressupostos.".into()];
    limitations.extend(confidence_unavailable_reason(method).map(String::from));
    if mean {
        limitations.push(if *reference == historical_contract() {
            "Correção plug-in não é garantia de ausência de viés em amostra finita; smearing e correção heterocedástica não são implementados."
        } else {
            "Correção plug-in não é garantia de ausência de viés em amostra finita; a correção heterocedástica não está implementada."
        }.into());
        limitations.push("O intervalo de predição conserva a inversão da escala transformada, sem aplicar o fator de correção da média aos limites.".into());
    } else if smearing {
        limitations.push("O smearing de Duan supõe erros com variância constante e não supõe normalidade; a correção heterocedástica da média não está implementada.".into());
        limitations.push("A estimativa depende dos resíduos da própria amostra e não é garantia de ausência de viés em amostra finita.".into());
        limitations.push("O intervalo de predição conserva a inversão da escala transformada, sem multiplicar os limites pelo fator de smearing.".into());
    } else if scale != "identity" {
        limitations.push("Inverter E[g(Y)|X] não produz E[Y|X] em geral; ramo e domínio devem ser identificáveis em todo o ponto e intervalo.".into());
    }
    let mut memory = vec![
        MemoryLine { label: "Escala de Y".into(), text: scale.into() },
        MemoryLine {
            label: "Método de retransformação".into(),
            text: if mean {
                "Média lognormal plug-in"
            } else if smearing {
                "Smearing de Duan"
            } else {
                "Inversa simples"
            }
            .into(),
        },
        MemoryLine { label: "Estimando".into(), text: estimand.into() },
        MemoryLine { label: "Fórmula".into(), text: formula.into() },
        MemoryLine { label: "Intervalo de confiança".into(), text: confidence_label.into() },
        MemoryLine { label: "Intervalo de predição".into(), text: prediction_label.into() },
    ];
    if let Some(branch) = inverse_branch {
        memory.push(MemoryLine {
            label: "Ramo da inversão".into(),
            text: if branch == InverseBranch::Negative {
                "Negativo".into()
            } else {
                "Positivo".into()
            },
        });
    }
    if let Some(assumptions) = assumptions {
        if let Some(normal) = &assumptions.normal_error_justification {
            memory.push(MemoryLine {
                label: "Pressuposto de normalidade".into(),
                text: normal.clone(),
            });
        }
        memory.push(MemoryLine {
            label: "Pressuposto de variância constante".into(),
            text: assumptions.constant_variance_justification.clone(),
        });
    }
    memory.push(MemoryLine { label: "Limitações".into(), text: limitations.join(" ") });
    if !diagnostic_reasons.is_empty() {
        memory.push(MemoryLine {
            label: "Pendências de diagnóstico".into(),
            text: diagnostic_reasons.join(" "),
        });
    }
    if let Some(pending) = &pending {
        memory
            .push(MemoryLine { label: "Pendência do motor".into(), text: pending.reason.clone() });
    }
    Description {
        contract: reference.clone(),
        method: method.into(),
        dependent_scale: scale.into(),
        estimand: estimand.into(),
        formula: formula.into(),
        requires_professional_review: scale != "identity",
        limitations,
        confidence_interval_label: confidence_label.into(),
        prediction_interval_label: prediction_label.into(),
        qualification_status: if diagnostic_reasons.is_empty() {
            "conditional".into()
        } else {
            "requires_review".into()
        },
        qualification_reasons: diagnostic_reasons,
        assumptions: assumptions.cloned(),
        variance_estimate: mean.then_some(variance),
        memory,
        inverse_branch,
        pending,
    }
}
