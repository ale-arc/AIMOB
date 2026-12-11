//! Fixed conservative joint region for an original-scale lognormal mean.
use crate::canonical::canonical_hash;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Contract {
    pub version: String,
    pub sha256: String,
}
pub fn contract() -> Contract {
    Contract {
        version: "1.0.0".into(),
        sha256: canonical_hash(
            &serde_json::from_str::<Value>(include_str!(
                "../../../../protocols/lognormal-mean-interval/1.0.0.json"
            ))
            .expect("mean interval protocol"),
        )
        .expect("canonical mean interval protocol"),
    }
}
pub fn validate(request: &super::RegressionRequest) -> Result<(), String> {
    if let Some(reference) = &request.lognormal_interval_contract {
        if *reference != contract() {
            return Err("Contrato do IC lognormal com versão ou hash divergente.".into());
        }
        if request.retransformation_contract.is_none()
            || request.numerical_contract.is_none()
            || request.inference_contract.is_none()
            || request.retransformation_method != "lognormal_mean"
            || !matches!(request.dependent_transformation.as_str(), "log" | "log10")
        {
            return Err("IC lognormal exige média lognormal, log/log10 e contratos numérico, de inferência e retransformação.".into());
        }
    }
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Bounds {
    pub low: f64,
    pub high: f64,
}
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Quantiles {
    pub student_t_95: f64,
    pub chi_squared_05: f64,
    pub chi_squared_95: f64,
}
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Inputs {
    pub eta_ln: f64,
    pub residual_variance_ln: f64,
    pub design_variance: f64,
    pub degrees_of_freedom: f64,
    pub source_log_base: String,
}
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Eligibility {
    pub precision: bool,
    pub adoption: bool,
    pub status: String,
    pub reasons: Vec<String>,
}
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Evidence {
    pub contract: Contract,
    pub family: String,
    pub target: String,
    pub nominal_confidence_level: f64,
    pub marginal_confidence_level: f64,
    pub coverage_lower_bound: f64,
    pub alpha_eta: f64,
    pub alpha_variance: f64,
    pub coverage_statement: String,
    pub assumptions: Vec<String>,
    pub sources: Vec<String>,
    pub mathematical_status: String,
    pub bounds: Option<Bounds>,
    pub unavailable_reason: Option<String>,
    pub inputs: Inputs,
    pub quantiles: Option<Quantiles>,
    pub eta_interval: Option<Bounds>,
    pub variance_interval: Option<Bounds>,
    pub eligibility: Eligibility,
    pub memory: Vec<super::retransformation::MemoryLine>,
}
pub fn blocked_reason() -> &'static str {
    "Família lognormal conservadora sem qualificação estatística independente e aplicabilidade normativa registradas; evidência complementar não habilita precisão ou adoção."
}
impl Evidence {
    pub fn converted(&self, base: f64, divide: bool) -> Result<Self, String> {
        self.validate()?;
        if !base.is_finite() || base <= 0. {
            return Err("Conversão do IC candidato exige base positiva e finita.".into());
        }
        let mut converted = self.clone();
        // Work with the declared base, never its possibly overflowing reciprocal.
        let shift = if divide { -base.ln() } else { base.ln() };
        converted.inputs.eta_ln += shift;
        if let Some(eta) = &mut converted.eta_interval {
            eta.low += shift;
            eta.high += shift;
        }
        if let Some(bounds) = &mut converted.bounds {
            bounds.low = if divide { bounds.low / base } else { bounds.low * base };
            bounds.high = if divide { bounds.high / base } else { bounds.high * base };
            if !bounds.low.is_finite()
                || !bounds.high.is_finite()
                || bounds.low <= 0.
                || bounds.high <= 0.
            {
                converted.bounds = None;
                converted.mathematical_status = "unavailable".into();
                converted.unavailable_reason = Some(
                    "Conversão do IC candidato fora da resolução numérica; extremos não truncados."
                        .into(),
                );
            }
        }
        converted.memory.push(super::retransformation::MemoryLine{label:"Conversão monetária do IC candidato".into(),text:format!("{} pela base positiva explicitamente declarada {base}; alvo, nível, alocação e bloqueio de elegibilidade preservados.", if divide { "Divisão" } else { "Multiplicação" })});
        converted.validate()?;
        Ok(converted)
    }
    pub fn validate(&self) -> Result<(), String> {
        if self.contract != contract()
            || self.family != "lognormal_mean_joint_conservative"
            || self.target != "original_conditional_arithmetic_mean"
            || self.nominal_confidence_level != 0.8
            || self.marginal_confidence_level != 0.9
            || self.coverage_lower_bound != 0.8
            || self.alpha_eta != 0.1
            || self.alpha_variance != 0.1
            || self.assumptions.len() != 3
            || self.sources != sources()
            || self.eligibility.precision
            || self.eligibility.adoption
            || self.eligibility.status != "complementary_not_qualified"
            || self.eligibility.reasons.is_empty()
        {
            return Err("Identidade, alocação ou elegibilidade do IC lognormal divergente.".into());
        }
        if [
            self.inputs.eta_ln,
            self.inputs.residual_variance_ln,
            self.inputs.design_variance,
            self.inputs.degrees_of_freedom,
        ]
        .iter()
        .any(|v| !v.is_finite())
        {
            return Err("Memória do IC lognormal com entrada não finita.".into());
        }
        if self.quantiles.as_ref().is_some_and(|q| {
            [q.student_t_95, q.chi_squared_05, q.chi_squared_95]
                .iter()
                .any(|v| !v.is_finite() || *v <= 0.)
                || q.chi_squared_05 >= q.chi_squared_95
        }) {
            return Err("Memória do IC lognormal com quantil inválido.".into());
        }
        match (self.mathematical_status.as_str(), &self.bounds, &self.unavailable_reason) {
            ("completed", Some(bounds), None)
                if bounds.low.is_finite()
                    && bounds.high.is_finite()
                    && bounds.low > 0.
                    && bounds.high >= bounds.low
                    && self.quantiles.is_some()
                    && self.eta_interval.is_some()
                    && self.variance_interval.is_some()
                    && self.inputs.residual_variance_ln > 0.
                    && self.inputs.design_variance >= 0.
                    && self.inputs.degrees_of_freedom > 0. =>
            {
                Ok(())
            }
            ("unavailable", None, Some(reason)) if !reason.trim().is_empty() => Ok(()),
            _ => Err("Resultado matemático do IC lognormal incoerente ou sem motivo.".into()),
        }
    }
}
fn sources() -> Vec<String> {
    let protocol: Value = serde_json::from_str(include_str!(
        "../../../../protocols/lognormal-mean-interval/1.0.0.json"
    ))
    .expect("mean interval protocol");
    serde_json::from_value(protocol["sources"].clone()).expect("protocol sources")
}

// Convergence is checked separately from the historical diagnostic gamma implementation.
fn chi_cdf(value: f64, df: f64) -> Result<f64, String> {
    if value == 0. {
        return Ok(0.);
    }
    let a = df / 2.;
    let x = value / 2.;
    let factor = (-x + a * x.ln() - super::math::ln_gamma(a)).exp();
    if x < a + 1. {
        let mut ap = a;
        let mut term = 1. / a;
        let mut sum = term;
        for _ in 0..8192 {
            ap += 1.;
            term *= x / ap;
            sum += term;
            if term.abs() < sum.abs() * 4. * f64::EPSILON {
                return Ok((sum * factor).clamp(0., 1.));
            }
        }
    } else {
        let mut b = x + 1. - a;
        let mut c = 1e300;
        let mut d = 1. / b;
        let mut h = d;
        for i in 1..=8192 {
            let i = i as f64;
            let an = -i * (i - a);
            b += 2.;
            d = an * d + b;
            if d.abs() < 1e-300 {
                d = 1e-300;
            }
            c = b + an / c;
            if c.abs() < 1e-300 {
                c = 1e-300;
            }
            d = 1. / d;
            let delta = d * c;
            h *= delta;
            if (delta - 1.).abs() < 4. * f64::EPSILON {
                return Ok((1. - factor * h).clamp(0., 1.));
            }
        }
    }
    Err("CDF qui-quadrado sem convergência no limite numérico declarado.".into())
}
fn quantile(df: f64, p: f64, cdf: impl Fn(f64, f64) -> Result<f64, String>) -> Result<f64, String> {
    if !df.is_finite() || df <= 0. || !p.is_finite() || p <= 0. || p >= 1. {
        return Err("Parâmetros inválidos do quantil.".into());
    }
    let (mut low, mut high) = (0., df.max(1.));
    for _ in 0..1024 {
        if cdf(high, df)? >= p {
            break;
        }
        high *= 2.;
        if !high.is_finite() {
            return Err("Quantil excede a resolução numérica.".into());
        }
    }
    if cdf(high, df)? < p {
        return Err("Quantil sem intervalo de busca finito.".into());
    }
    for _ in 0..128 {
        let mid = low + (high - low) / 2.;
        let probability = cdf(mid, df)?;
        if !probability.is_finite() {
            return Err("CDF indisponível para o quantil.".into());
        }
        if probability < p {
            low = mid;
        } else {
            high = mid;
        }
    }
    let value = low + (high - low) / 2.;
    if !value.is_finite() || value <= 0. || (cdf(value, df)? - p).abs() > 1e-10 {
        return Err("Quantil não computável na tolerância declarada.".into());
    }
    Ok(value)
}
fn critical(df: f64) -> Result<Quantiles, String> {
    Ok(Quantiles {
        student_t_95: quantile(df, 0.95, |x, df| {
            Ok(1. - 0.5 * super::math::student_t_pvalue(x, df))
        })?,
        chi_squared_05: quantile(df, 0.05, chi_cdf)?,
        chi_squared_95: quantile(df, 0.95, chi_cdf)?,
    })
}
pub fn calculate(
    request: &super::RegressionRequest,
    eta: f64,
    variance: f64,
    v: f64,
    df: f64,
) -> Evidence {
    let a = if request.dependent_transformation == "log10" { std::f64::consts::LN_10 } else { 1. };
    let inputs = Inputs {
        eta_ln: a * eta,
        residual_variance_ln: a * a * variance,
        design_variance: v,
        degrees_of_freedom: df,
        source_log_base: request.dependent_transformation.clone(),
    };
    let mut reasons = vec![blocked_reason().into()];
    if let Ok(Some(scope)) = super::inference_scope::assess(request) {
        if !scope.selection.pre_specified_scope
            || scope.selection.provenance.known_same_sample_selection
        {
            reasons.push("Seleção na mesma amostra ou origem desconhecida não sustenta a garantia para modelo previamente especificado.".into());
        }
    } else {
        reasons.push("Proveniência de modelo previamente especificado não estabelecida.".into());
    }
    let mut evidence=Evidence{contract:contract(),family:"lognormal_mean_joint_conservative".into(),target:"original_conditional_arithmetic_mean".into(),nominal_confidence_level:0.8,marginal_confidence_level:0.9,coverage_lower_bound:0.8,alpha_eta:0.1,alpha_variance:0.1,
        coverage_statement:"Cobertura de pelo menos 80% pela desigualdade da união, condicionada às hipóteses e ao modelo fixado; não exatamente 80%.".into(),
        assumptions:vec!["Erros normais, independentes e homocedásticos.".into(),"Desenho apropriado, de posto completo, modelo e transformação previamente especificados.".into(),"Y estritamente positiva e graus de liberdade residuais positivos.".into()],sources:sources(),
        mathematical_status:"unavailable".into(),bounds:None,unavailable_reason:None,inputs,quantiles:None,eta_interval:None,variance_interval:None,
        eligibility:Eligibility{precision:false,adoption:false,status:"complementary_not_qualified".into(),reasons},memory:vec![]};
    let mut calculation = || -> Result<Bounds, String> {
        if request.confidence_level != 0.8 {
            return Err("Esta família conservadora foi definida somente para confiança nominal de 80%; outros níveis não são relabelados.".into());
        }
        let x = &evidence.inputs;
        if !x.eta_ln.is_finite()
            || !x.residual_variance_ln.is_finite()
            || x.residual_variance_ln <= 0.
            || !v.is_finite()
            || v < 0.
            || !df.is_finite()
            || df <= 0.
        {
            return Err("IC lognormal indisponível: variância residual, graus de liberdade ou variância de desenho inválidos/degenerados.".into());
        }
        let qs = critical(df)?;
        let margin = qs.student_t_95 * x.residual_variance_ln.sqrt() * v.sqrt();
        let eta = Bounds { low: x.eta_ln - margin, high: x.eta_ln + margin };
        let vars = Bounds {
            low: df * x.residual_variance_ln / qs.chi_squared_95,
            high: df * x.residual_variance_ln / qs.chi_squared_05,
        };
        if [eta.low, eta.high, vars.low, vars.high].iter().any(|x| !x.is_finite()) {
            return Err("Extremo marginal do IC lognormal não representável.".into());
        }
        evidence.quantiles = Some(qs);
        evidence.eta_interval = Some(eta.clone());
        evidence.variance_interval = Some(vars.clone());
        let bounds = Bounds {
            low: (eta.low + vars.low / 2.).exp(),
            high: (eta.high + vars.high / 2.).exp(),
        };
        if [eta.low, eta.high, vars.low, vars.high, bounds.low, bounds.high]
            .iter()
            .any(|x| !x.is_finite())
            || bounds.low <= 0.
            || bounds.high <= 0.
            || bounds.low > bounds.high
        {
            return Err("Extremo do IC lognormal não representável: overflow/underflow ou limite inválido; não foi truncado nem substituído por zero.".into());
        }
        Ok(bounds)
    };
    match calculation() {
        Ok(bounds) => {
            evidence.mathematical_status = "completed".into();
            evidence.bounds = Some(bounds);
        }
        Err(reason) => evidence.unavailable_reason = Some(reason),
    }
    evidence.memory=vec![super::retransformation::MemoryLine{label:"Família do IC candidato da média".into(),text:"Região conjunta conservadora v1; nominal 80%, duas marginais de 90%, alocação pré-fixada 0,10/0,10.".into()},super::retransformation::MemoryLine{label:"Cobertura condicional".into(),text:evidence.coverage_statement.clone()},super::retransformation::MemoryLine{label:"Elegibilidade de precisão e adoção".into(),text:evidence.eligibility.reasons.join(" ")}];
    evidence
}
