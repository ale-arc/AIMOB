//! Sealed statistical policy. Values and comparison operators govern the calculation.
use crate::assurance::assurance_hash;
use serde_json::{Value, json};
use std::collections::BTreeSet;

/// Regra de empate nos limites (ADR 0053): `|valor|` e o limite coincidem quando a distância
/// entre eles não passa de 64·ε·max(|valor|, |limite|). Nenhum arredondamento decimal.
pub fn on_boundary(value: f64, limit: f64) -> bool {
    (value.abs() - limit.abs()).abs() <= 64. * f64::EPSILON * value.abs().max(limit.abs())
}

/// `|valor| ≥ limite`, com o empate do lado inclusivo.
pub fn absolute_at_least(value: f64, limit: f64) -> bool {
    value.abs() >= limit || on_boundary(value, limit)
}

/// `|valor| ≤ limite`, com o empate do lado inclusivo.
pub fn absolute_at_most(value: f64, limit: f64) -> bool {
    value.abs() <= limit || on_boundary(value, limit)
}

/// Comparison a policy declares between a statistic and its limit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Comparison {
    AbsoluteAtLeast,
    AbsoluteGreaterThan,
    GreaterThan,
    LessThan,
}
impl Comparison {
    pub const ALL: [Self; 4] =
        [Self::AbsoluteAtLeast, Self::AbsoluteGreaterThan, Self::GreaterThan, Self::LessThan];
    fn parse(declared: &str) -> Option<Self> {
        Some(match declared {
            "absolute_at_least" => Self::AbsoluteAtLeast,
            "absolute_greater_than" => Self::AbsoluteGreaterThan,
            "greater_than" => Self::GreaterThan,
            "less_than" => Self::LessThan,
            _ => return None,
        })
    }
    fn holds(self, value: f64, limit: f64) -> bool {
        match self {
            Self::AbsoluteAtLeast => absolute_at_least(value, limit),
            Self::AbsoluteGreaterThan => value.abs() > limit,
            Self::GreaterThan => value > limit,
            Self::LessThan => value < limit,
        }
    }
    pub fn operator(self) -> &'static str {
        match self {
            Self::AbsoluteAtLeast => ">=",
            Self::AbsoluteGreaterThan | Self::GreaterThan => ">",
            Self::LessThan => "<",
        }
    }
    /// Whether the comparison reads the absolute value of the statistic.
    pub fn absolute(self) -> bool {
        matches!(self, Self::AbsoluteAtLeast | Self::AbsoluteGreaterThan)
    }
}

#[derive(Clone, Debug)]
pub struct Policy {
    pub document: Value,
}
pub fn reference_document() -> Value {
    serde_json::from_str(include_str!(
        "../../../../assurance/policies/statistical-policy/1.2.0.json"
    ))
    .expect("reference statistical policy")
}
impl Policy {
    pub fn resolve(reference: Option<&Value>, document: Option<&Value>) -> Result<Self, String> {
        let document = document.cloned().unwrap_or_else(reference_document);
        for key in ["policyId", "policyVersion", "label"] {
            if document[key]
                .as_str()
                .is_none_or(|value| value.trim().is_empty() || value.len() > 1000)
            {
                return Err("Política estatística sem identidade, versão ou rótulo válidos.".into());
            }
        }
        let mut unsigned = document.clone();
        unsigned.as_object_mut().ok_or("Política deve ser objeto.")?.remove("policyHash");
        let hash = assurance_hash(&unsigned).map_err(|e| e.to_string())?;
        if document["policyHash"].as_str() != Some(&hash) {
            return Err("Hash da política estatística divergente.".into());
        }
        if let Some(reference) = reference {
            for key in ["policyId", "policyVersion", "policyHash", "classification"] {
                if reference[key] != document[key] {
                    return Err("Referência não corresponde à política estatística selada.".into());
                }
            }
        }
        match document["classification"].as_str() {
            Some("reference") => {
                let manifest: Value =
                    serde_json::from_str(include_str!("../../../../assurance/manifest.json"))
                        .map_err(|e| e.to_string())?;
                let key = format!(
                    "{}@{}",
                    document["policyId"].as_str().ok_or("Política sem identidade.")?,
                    document["policyVersion"].as_str().ok_or("Política sem versão.")?
                );
                if manifest["entries"][&key]["documentHash"].as_str() != Some(&hash) {
                    return Err("Política de referência não autorizada pelo manifesto.".into());
                }
            }
            Some("custom")
                if document["label"].as_str().is_some_and(|s| s.contains("não normativa")) => {}
            _ => return Err("Classificação da política estatística inválida.".into()),
        }
        let policy = Self { document };
        policy.validate()?;
        Ok(policy)
    }
    fn validate(&self) -> Result<(), String> {
        let sources = self.document["sources"].as_array().ok_or("Política sem fontes.")?;
        let ids: BTreeSet<_> = sources.iter().filter_map(|s| s["id"].as_str()).collect();
        if ids.len() != sources.len()
            || sources.iter().any(|s| s["provenance"].as_str().is_none_or(|p| p.trim().is_empty()))
        {
            return Err("Fontes da política inválidas ou repetidas.".into());
        }
        fn references(value: &Value, ids: &BTreeSet<&str>) -> Result<(), String> {
            if let Some(object) = value.as_object() {
                for (key, value) in object {
                    if key.ends_with("SourceId") || key == "sourceId" {
                        if !value.as_str().is_some_and(|id| ids.contains(id)) {
                            return Err("Limiar sem fonte existente na política.".into());
                        }
                    } else {
                        references(value, ids)?;
                    }
                }
            }
            Ok(())
        }
        references(&self.document["thresholds"], &ids)?;
        for (key, statistic) in [
            ("residualOutlier", "studentized_residual_internal"),
            ("influentialPoint", "cooks_distance"),
            ("multicollinearity", "variance_inflation_factor"),
            ("correlationAlert", "pearson_correlation"),
            ("autocorrelationScreening", "durbin_watson"),
        ] {
            if self.document["thresholds"][key]["statistic"] != statistic {
                return Err(format!("Estatística da política não implementada: {key}."));
            }
        }
        for (key, supported) in [
            ("diagnosticSignificanceLevel", ["normality", "homoscedasticity"]),
            ("serialSignificanceLevel", ["durbin_watson_inferential", "breusch_godfrey_lm_1"]),
        ] {
            let declared = self.document["thresholds"][key]["appliesTo"]
                .as_array()
                .ok_or_else(|| format!("Escopo de significância ausente: {key}."))?;
            if declared.len() != supported.len()
                || supported.iter().any(|name| {
                    declared.iter().filter(|value| value.as_str() == Some(name)).count() != 1
                })
            {
                return Err(format!("Escopo de significância não implementado: {key}."));
            }
        }
        for key in [
            "residualOutlier",
            "influentialPoint",
            "multicollinearity",
            "correlationAlert",
            "diagnosticSignificanceLevel",
            "serialSignificanceLevel",
            "influenceReferenceLines",
            "autocorrelationScreening",
            "robustInferenceReference",
        ] {
            if !self.document["thresholds"][key]["sourceId"]
                .as_str()
                .is_some_and(|source| ids.contains(source))
            {
                return Err(format!("Limiar sem fonte existente: {key}."));
            }
        }
        for (key, field) in [
            ("residualOutlier", "value"),
            ("influentialPoint", "numerator"),
            ("multicollinearity", "value"),
            ("multicollinearity", "attentionValue"),
            ("correlationAlert", "value"),
            ("diagnosticSignificanceLevel", "value"),
            ("serialSignificanceLevel", "value"),
            ("influenceReferenceLines", "dffitsMultiplier"),
            ("influenceReferenceLines", "dfbetasMultiplier"),
            ("autocorrelationScreening", "noAlertMinimum"),
            ("autocorrelationScreening", "noAlertMaximum"),
        ] {
            self.number(key, field)?;
        }
        for key in ["residualOutlier", "influentialPoint", "multicollinearity", "correlationAlert"]
        {
            self.comparison(key)?;
        }
        if self.diagnostic_alpha() <= 0.
            || self.diagnostic_alpha() >= 1.
            || self.serial_alpha() <= 0.
            || self.serial_alpha() >= 1.
        {
            return Err("Alpha estatístico deve estar entre zero e um.".into());
        }
        if self.number("multicollinearity", "attentionValue")?
            > self.number("multicollinearity", "value")?
            || self.number("autocorrelationScreening", "noAlertMinimum")?
                > self.number("autocorrelationScreening", "noAlertMaximum")?
        {
            return Err("Faixas da política têm limites invertidos.".into());
        }
        if !["HC0", "HC1", "HC2", "HC3"].contains(&self.robust_reference()) {
            return Err("Estimador robusto de referência não suportado.".into());
        }
        if self.document["thresholds"]["influentialPoint"]["formula"]
            != "numerator_over_observations"
            || self.document["thresholds"]["sanitationCriteria"]["studentizedResidual"]["thresholdKey"]
                != "residualOutlier"
        {
            return Err("Fórmula ou vínculo de limiar não suportado.".into());
        }
        Ok(())
    }
    fn number(&self, key: &str, field: &str) -> Result<f64, String> {
        self.document["thresholds"][key][field]
            .as_f64()
            .filter(|v| v.is_finite() && *v >= 0.)
            .ok_or_else(|| format!("Limiar inválido: {key}.{field}."))
    }
    pub fn value(&self, key: &str, field: &str) -> f64 {
        self.number(key, field).expect("validated threshold")
    }
    fn comparison(&self, key: &str) -> Result<Comparison, String> {
        self.document["thresholds"][key]["comparison"]
            .as_str()
            .and_then(Comparison::parse)
            .ok_or_else(|| format!("Operador da política não suportado: {key}."))
    }
    fn compare(&self, key: &str, value: f64, limit: f64) -> bool {
        self.comparison(key).expect("validated operator").holds(value, limit)
    }
    pub fn outlier_comparison(&self) -> Comparison {
        self.comparison("residualOutlier").expect("validated operator")
    }
    pub fn influential(&self, value: f64, observations: usize) -> bool {
        self.compare(
            "influentialPoint",
            value,
            self.value("influentialPoint", "numerator") / observations as f64,
        )
    }
    pub fn acceptable_vif(&self, value: f64) -> bool {
        self.compare("multicollinearity", value, self.value("multicollinearity", "value"))
    }
    pub fn diagnostic_alpha(&self) -> f64 {
        self.value("diagnosticSignificanceLevel", "value")
    }
    pub fn serial_alpha(&self) -> f64 {
        self.value("serialSignificanceLevel", "value")
    }
    pub fn robust_reference(&self) -> &str {
        self.document["thresholds"]["robustInferenceReference"]["referenceCovarianceType"]
            .as_str()
            .unwrap_or("")
    }
    pub fn reference(&self) -> Value {
        json!({"policyId":self.document["policyId"],"policyVersion":self.document["policyVersion"],"policyHash":self.document["policyHash"],"classification":self.document["classification"],"label":self.document["label"]})
    }
}

/// Screening thresholds actually applied by a calculation: the effective sealed policy when the
/// inference contract is present, otherwise the literal constants of the earlier producer. Without
/// a policy the outlier criterion is the one the policy declares, `absolute_at_least` 2 (#53).
#[derive(Clone, Copy, Debug)]
pub struct Screening<'a>(pub Option<&'a Policy>);
impl Screening<'_> {
    pub fn diagnostic_alpha(&self) -> f64 {
        self.0.map_or(0.05, Policy::diagnostic_alpha)
    }
    pub fn outlier_limit(&self) -> f64 {
        self.0.map_or(2.0, |policy| policy.value("residualOutlier", "value"))
    }
    pub fn outlier_comparison(&self) -> Comparison {
        self.0.map_or(Comparison::AbsoluteAtLeast, Policy::outlier_comparison)
    }
    pub fn outlier(&self, value: f64) -> bool {
        self.outlier_comparison().holds(value, self.outlier_limit())
    }
    pub fn influence_numerator(&self) -> f64 {
        self.0.map_or(4.0, |policy| policy.value("influentialPoint", "numerator"))
    }
    pub fn influential(&self, value: f64, observations: usize) -> bool {
        self.0.map_or(value > 4.0 / observations as f64, |policy| {
            policy.influential(value, observations)
        })
    }
    pub fn vif_limit(&self) -> f64 {
        self.0.map_or(10.0, |policy| policy.value("multicollinearity", "value"))
    }
    pub fn acceptable_vif(&self, value: f64) -> bool {
        self.0.map_or(value < 10.0, |policy| policy.acceptable_vif(value))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empate_no_limite_fica_do_lado_inclusivo_sem_arredondar_lacuna_material() {
        let just_below = 2.0 * (1.0 - 4.0 * f64::EPSILON);
        assert!(absolute_at_least(-2.0, 2.0) && absolute_at_least(just_below, 2.0));
        assert!(!absolute_at_least(1.9999, 2.0));
        assert!(absolute_at_most(1.64 * (1.0 + 4.0 * f64::EPSILON), 1.64));
        assert!(!absolute_at_most(1.6401, 1.64));
    }

    #[test]
    fn sem_politica_o_discrepante_segue_o_criterio_da_politica() {
        let policy = Policy { document: reference_document() };
        for value in [2.0, -2.0, 2.0 * (1.0 - 4.0 * f64::EPSILON), 1.9999, 2.0001] {
            assert_eq!(
                Screening(None).outlier(value),
                Screening(Some(&policy)).outlier(value),
                "{value}"
            );
        }
    }
}
