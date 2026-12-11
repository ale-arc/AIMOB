//! Estimands, admissible inverse branches and qualified original-scale projections.
use super::transforms::{InverseBranch, invert_on_branch};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Contract {
    pub version: String,
    pub sha256: String,
}
pub fn contract() -> Contract {
    Contract {
        version: "1.0.0".into(),
        sha256: crate::canonical::sha256_hex(include_bytes!(
            "../../../../protocols/y-retransformation/1.0.0.json"
        )),
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Method {
    InverseFunction,
    LognormalMean,
}
impl Method {
    pub fn key(&self) -> &'static str {
        match self {
            Self::InverseFunction => "inverse_function",
            Self::LognormalMean => "lognormal_mean",
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Assumptions {
    pub normal_error_justification: String,
    pub constant_variance_justification: String,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Configuration {
    pub method: Method,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assumptions: Option<Assumptions>,
}
impl Configuration {
    pub fn validate(&self, scale: &str) -> Result<(), String> {
        if self.method == Method::LognormalMean {
            if !matches!(scale, "log" | "log10") {
                return Err("Média lognormal admite somente Y em log ou log10.".into());
            }
            let assumptions = self.assumptions.as_ref().ok_or("Declare e justifique normalidade e variância constante dos erros condicionais para a média lognormal.")?;
            for justification in [
                &assumptions.normal_error_justification,
                &assumptions.constant_variance_justification,
            ] {
                if !(10..=4000)
                    .contains(&justification.chars().filter(|c| !c.is_whitespace()).count())
                {
                    return Err("Cada pressuposto da média lognormal exige justificativa entre 10 e 4000 caracteres.".into());
                }
            }
        } else if self.assumptions.is_some() {
            return Err("Pressupostos da média lognormal não se aplicam à inversa simples.".into());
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
    if reference.is_some_and(|reference| *reference != contract()) {
        return Err("Versão ou hash de retransformação divergente.".into());
    }
    let method = match method {
        "inverse_function" => Method::InverseFunction,
        "lognormal_mean" if reference.is_some() => Method::LognormalMean,
        _ => return Err(
            "Este motor não implementa o estimador de retransformação solicitado nesse contrato."
                .into(),
        ),
    };
    Configuration { method, assumptions: assumptions.cloned() }.validate(scale)
}
pub fn branch(values: &[f64], scale: &str) -> Result<Option<InverseBranch>, String> {
    // Among the offline transformations only Y² and 1/Y² have two real inverse branches.
    if !matches!(scale, "square" | "inverse_square") {
        return Ok(None);
    }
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
    (method=="lognormal_mean").then_some("IC da média lognormal indisponível: incerteza da variância estimada não qualificada por um IC do parâmetro transformado.")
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
}
pub fn describe(
    method: &str,
    scale: &str,
    assumptions: Option<&Assumptions>,
    variance: f64,
    diagnostic_reasons: Vec<String>,
    inverse_branch: Option<InverseBranch>,
) -> Description {
    let mean = method == "lognormal_mean";
    let estimand = if mean {
        "Média aritmética condicional sob modelo lognormal declarado (estimador plug-in)."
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
    } else {
        "g⁻¹(μ̂), μ̂ = estimativa de E[g(Y) | X]"
    };
    let confidence_label = if mean {
        "IC da média condicional lognormal"
    } else if scale == "identity" {
        "IC da média condicional de Y"
    } else {
        "IC da inversa do parâmetro médio transformado"
    };
    let prediction_label = "Intervalo de predição de uma observação individual de Y";
    let mut limitations=vec!["Intervalos clássicos pressupõem erros normais com variância constante e especificação adequada; diagnósticos não comprovam esses pressupostos.".into()];
    if mean {
        limitations.push(
            confidence_unavailable_reason(method)
                .expect("mean estimator has unavailable confidence")
                .into(),
        );
        limitations.push("Correção plug-in não é garantia de ausência de viés em amostra finita; smearing e correção heterocedástica não são implementados.".into());
        limitations.push("O intervalo de predição conserva a inversão da escala transformada, sem aplicar o fator de correção da média aos limites.".into());
    } else if scale != "identity" {
        limitations.push("Inverter E[g(Y)|X] não produz E[Y|X] em geral; ramo e domínio devem ser identificáveis em todo o ponto e intervalo.".into());
    }
    let mut memory = vec![
        MemoryLine { label: "Escala de Y".into(), text: scale.into() },
        MemoryLine {
            label: "Método de retransformação".into(),
            text: if mean { "Média lognormal plug-in".into() } else { "Inversa simples".into() },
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
        memory.push(MemoryLine {
            label: "Pressuposto de normalidade".into(),
            text: assumptions.normal_error_justification.clone(),
        });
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
    Description {
        contract: contract(),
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
    }
}
