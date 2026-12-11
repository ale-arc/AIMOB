//! Single reader of the sealed normative profile rules shared by every method of the engine.
//!
//! The engine never carries a normative constant: limits come from the profile sealed with the
//! execution (ADR 0001, ADR 0028). Missing rules surface as unavailable evidence with a reason.
use crate::canonical::canonical_hash;
use serde_json::{Value, json};

/// Loads an embedded official profile document by version.
pub fn official_document(version: &str) -> Result<Value, String> {
    let source = match version {
        "2011.v1" => include_str!("../../../normative/profiles/NBR14653-2-2011.v1.json"),
        "2011.v2" => include_str!("../../../normative/profiles/NBR14653-2-2011.v2.json"),
        "2011.v3" => include_str!("../../../normative/profiles/NBR14653-2-2011.v3.json"),
        "2011.v4" => include_str!("../../../normative/profiles/NBR14653-2-2011.v4.json"),
        "2011.v5" => include_str!("../../../normative/profiles/NBR14653-2-2011.v5.json"),
        _ => return Err("Perfil não disponível; forneça documento selado.".into()),
    };
    serde_json::from_str(source).map_err(|e| e.to_string())
}

/// Verifies the seal, the classification and, for official profiles, the manifest entry.
pub fn verify_document(document: &Value) -> Result<(), String> {
    let manifest: Value =
        serde_json::from_str(include_str!("../../../normative/profiles/official-manifest.json"))
            .map_err(|e| e.to_string())?;
    let mut unsigned = document.clone();
    unsigned.as_object_mut().ok_or("Perfil deve ser objeto.")?.remove("profileHash");
    let hash = canonical_hash(&unsigned).map_err(|e| e.to_string())?;
    if document["profileHash"].as_str() != Some(&hash) {
        return Err("Hash do perfil normativo divergente.".into());
    }
    match document["classification"].as_str() {
        Some("official") => {
            let key = format!(
                "{}@{}",
                document["profileId"].as_str().ok_or("Perfil sem identidade.")?,
                document["profileVersion"].as_str().ok_or("Perfil sem versão.")?
            );
            if manifest[&key]["profileHash"].as_str() != Some(&hash) {
                return Err("Perfil oficial não autorizado pelo manifesto.".into());
            }
            Ok(())
        }
        Some("custom")
            if document["label"].as_str().is_some_and(|s| s.contains("não normativo")) =>
        {
            Ok(())
        }
        _ => Err("Classificação do perfil inválida.".into()),
    }
}

/// Resolves and verifies the profile document of an execution.
pub fn resolve(document: Option<&Value>, version: &str) -> Result<Value, String> {
    let document = match document {
        Some(document) => document.clone(),
        None => official_document(version)?,
    };
    verify_document(&document)?;
    Ok(document)
}

/// Resolves the document a profile reference names and checks the reference against it: the
/// published identity must be the one whose rules are applied. A reference without a version
/// is refused instead of falling back to another edition.
pub fn resolve_reference(reference: &Value, document: Option<&Value>) -> Result<Value, String> {
    let version = reference["profileVersion"]
        .as_str()
        .ok_or("Referência de perfil sem versão; escolha o perfil selado explicitamente.")?;
    let resolved = resolve(document, version)?;
    for key in ["profileId", "profileVersion", "profileHash", "classification"] {
        if reference[key] != resolved[key] {
            return Err("Referência não corresponde ao perfil selado.".into());
        }
    }
    Ok(resolved)
}

/// Table 5 of the sealed profile: the best grade whose maximum relative width admits `width`.
/// `None` means the width exceeds the last grade the profile classifies.
pub fn precision_grade(profile: &Value, width: f64) -> Result<Option<&'static str>, String> {
    let limits = &profile["rules"]["precision"]["maximumRelativeIntervalWidthPercent"];
    let mut grade = None;
    for candidate in ["I", "II", "III"] {
        let limit = limits[candidate]
            .as_f64()
            .ok_or("Perfil não declara a amplitude máxima da Tabela 5.")?;
        if width <= limit {
            grade = Some(candidate);
        }
    }
    Ok(grade)
}

/// Largest relative width the profile still classifies (the limit of Grade I).
pub fn precision_last_limit(profile: &Value) -> Result<f64, String> {
    profile["rules"]["precision"]["maximumRelativeIntervalWidthPercent"]["I"]
        .as_f64()
        .ok_or_else(|| "Perfil não declara a amplitude máxima da Tabela 5.".into())
}

/// Closed interval on the original scale of the estimate.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    pub low: f64,
    pub high: f64,
}
impl Bounds {
    pub fn from_json(value: &Value) -> Option<Self> {
        Some(Self { low: value["low"].as_f64()?, high: value["high"].as_f64()? })
    }
    pub fn to_json(self) -> Value {
        json!({"low":self.low,"high":self.high})
    }
    pub fn contains(self, value: f64) -> bool {
        self.low <= value && value <= self.high
    }
    /// An empty intersection is a fact with a reason, never a zero-width interval.
    pub fn intersect(self, other: Self) -> Option<Self> {
        let low = self.low.max(other.low);
        let high = self.high.min(other.high);
        (low <= high).then_some(Self { low, high })
    }
}

/// Arbitration field of 8.2.1.5, symmetric on the original scale of Y.
#[derive(Clone, Debug)]
pub struct ArbitrationRule {
    pub maximum_deviation_percent: f64,
    pub reference_id: Value,
}
impl ArbitrationRule {
    pub fn read(profile: &Value) -> Result<Self, String> {
        let rule = &profile["rules"]["arbitration"];
        let maximum_deviation_percent = rule["maximumDeviationPercent"]
            .as_f64()
            .filter(|value| value.is_finite() && (0.0..100.0).contains(value))
            .ok_or("Perfil não declara o campo de arbítrio (8.2.1.5).")?;
        Ok(Self { maximum_deviation_percent, reference_id: rule["referenceId"].clone() })
    }
    /// The field is a proportion of the central estimate, so it needs a positive estimate.
    pub fn field(&self, estimate: f64) -> Result<Bounds, String> {
        if !estimate.is_finite() || estimate <= 0.0 {
            return Err(
                "A estimativa central não é positiva; o campo de arbítrio não é computável.".into(),
            );
        }
        let ratio = self.maximum_deviation_percent / 100.0;
        Ok(Bounds { low: estimate * (1.0 - ratio), high: estimate * (1.0 + ratio) })
    }
}

/// Which statistical interval A.10 intersects with the arbitration field.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StatisticalInterval {
    Confidence,
    Prediction,
}

/// Admissible value interval of A.10, read from `rules.admissibleValue`.
#[derive(Clone, Debug)]
pub struct AdmissibleRule {
    pub reference_id: Value,
    market_value: Option<(StatisticalInterval, f64)>,
    price: Option<(StatisticalInterval, f64)>,
}
impl AdmissibleRule {
    pub fn read(profile: &Value) -> Result<Self, String> {
        let rule = &profile["rules"]["admissibleValue"];
        if rule["operation"].as_str() != Some("intersection")
            || rule["arbitrationField"].as_str() != Some("plus_minus_percentage")
        {
            return Err("Perfil não declara o intervalo admissível (A.10).".into());
        }
        Ok(Self {
            reference_id: rule["referenceId"].clone(),
            market_value: parse_interval(&rule["marketValueInterval"]),
            price: parse_interval(&rule["priceInterval"]),
        })
    }
    /// Intersects the field with the interval that A.10 declares for the market value or price.
    pub fn intersect(
        &self,
        field: Bounds,
        price: bool,
        level: f64,
        confidence: Option<Bounds>,
        prediction: Option<Bounds>,
    ) -> Result<Bounds, String> {
        let (label, declared) =
            if price { ("preço", self.price) } else { ("valor de mercado", self.market_value) };
        let (kind, expected) =
            declared.ok_or_else(|| format!("Perfil não declara o intervalo de {label} (A.10)."))?;
        let (name, interval) = match kind {
            StatisticalInterval::Confidence => ("IC", confidence),
            StatisticalInterval::Prediction => ("IP", prediction),
        };
        if (level - expected).abs() > 1e-12 {
            return Err(format!(
                "A.10 exige {name} de {}%; a execução usou {}%.",
                expected * 100.0,
                level * 100.0
            ));
        }
        let interval = interval.ok_or_else(|| format!("{name} indisponível nesta projeção."))?;
        field.intersect(interval).ok_or_else(|| {
            format!("O campo de arbítrio não intercepta o {name}; interseção vazia.")
        })
    }
}

fn parse_interval(value: &Value) -> Option<(StatisticalInterval, f64)> {
    let raw = value.as_str()?;
    let (kind, level) = if let Some(level) = raw.strip_prefix("confidence_interval_") {
        (StatisticalInterval::Confidence, level)
    } else {
        (StatisticalInterval::Prediction, raw.strip_prefix("prediction_interval_")?)
    };
    let level = level.parse::<f64>().ok().filter(|l| *l > 0.0 && *l < 100.0)?;
    Some((kind, level / 100.0))
}

/// Minimum count per category of A.2 a, by sample-size band.
#[derive(Clone, Debug)]
pub struct ClassMinimum {
    pub representations: Vec<String>,
    bands: Vec<Value>,
}
impl ClassMinimum {
    pub fn read(profile: &Value) -> Result<Self, String> {
        let rule = &profile["rules"]["micronumerosity"]["classMinimum"];
        let representations = rule["representations"]
            .as_array()
            .map(|items| items.iter().filter_map(|r| r.as_str().map(String::from)).collect())
            .ok_or("Perfil não declara o mínimo por classe (A.2 a).")?;
        let bands = rule["bands"]
            .as_array()
            .filter(|bands| !bands.is_empty())
            .cloned()
            .ok_or("Perfil não declara as faixas do mínimo por classe (A.2 a).")?;
        Ok(Self { representations, bands })
    }
    /// Returns the band applied and the minimum count it requires for a sample of `n` data.
    pub fn minimum_for(&self, n: usize) -> Result<(Value, u64), String> {
        let size = n as f64;
        let band = self
            .bands
            .iter()
            .find(|band| {
                band["minimumSampleSizeExclusive"].as_f64().is_none_or(|lower| size > lower)
                    && band["maximumSampleSize"].as_f64().is_none_or(|upper| size <= upper)
            })
            .ok_or("Nenhuma faixa do perfil cobre o tamanho da amostra.")?;
        let minimum = band["minimum"]
            .as_f64()
            .filter(|m| m.is_finite() && *m >= 0.0)
            .ok_or("Mínimo por classe inválido no perfil.")?;
        let required = match (band["minimumKind"].as_str(), band["rounding"].as_str()) {
            (Some("absolute"), _) => minimum.ceil(),
            // Tolerance absorbs binary noise such as 0.1 × 70 = 7.000000000000001.
            (Some("proportion"), Some("ceiling")) => (minimum * size - 1e-9).ceil(),
            _ => return Err("Faixa do mínimo por classe com regra desconhecida.".into()),
        };
        Ok((band.clone(), required as u64))
    }
}

/// Variable of the model as the micronumerosity check sees it.
pub struct ClassVariable<'a> {
    pub key: &'a str,
    pub representation: Option<&'a str>,
    pub values: Vec<f64>,
}

/// A.2 a evidence: n ≥ multiplier·(k+offset) and the minimum count per code category.
pub fn micronumerosity(profile: &Value, variables: &[ClassVariable<'_>], n: usize) -> Value {
    let rule = &profile["rules"]["micronumerosity"];
    let k = variables.len();
    let minimum_data = match (
        rule["minimumData"]["multiplier"].as_u64(),
        rule["minimumData"]["variableOffset"].as_u64(),
    ) {
        (Some(multiplier), Some(offset)) => {
            let required = multiplier * (k as u64 + offset);
            json!({"required":required,"observed":n,"status":if n as u64 >= required {"met"} else {"not_met"}})
        }
        _ => {
            json!({"required":null,"observed":n,"status":"unavailable","reason":"Perfil não declara o mínimo de dados (A.2 a)."})
        }
    };
    let class = ClassMinimum::read(profile).and_then(|rule| {
        let (band, minimum) = rule.minimum_for(n)?;
        Ok((rule, band, minimum))
    });
    let (class_minimum, checks, class_reason) = match class {
        Ok((rule, band, minimum)) => {
            let checks: Vec<_> = variables
                .iter()
                .filter(|v| {
                    v.representation.is_some_and(|r| rule.representations.iter().any(|x| x == r))
                })
                .map(|variable| class_check(variable, minimum))
                .collect();
            (
                json!({"minimum":minimum,"band":band,"representations":rule.representations}),
                checks,
                None,
            )
        }
        Err(reason) => (Value::Null, Vec::new(), Some(reason)),
    };
    let failing: Vec<_> = checks.iter().filter(|c| c["status"] == "not_met").collect();
    let status = if minimum_data["status"] == "not_met" || !failing.is_empty() {
        "not_met"
    } else if class_reason.is_some() || minimum_data["status"] == "unavailable" {
        "unavailable"
    } else {
        "met"
    };
    let reason = if !failing.is_empty() {
        Some(format!(
            "Micronumerosidade (A.2 a): {} abaixo do mínimo por classe; pressuposto obrigatório não atendido, sem grau candidato.",
            failing
                .iter()
                .flat_map(|check| {
                    check["categories"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter(|c| c["status"] == "not_met")
                        .map(move |c| {
                            format!(
                                "{} = {} com {} dado(s), mínimo {}",
                                check["variable"].as_str().unwrap_or(""),
                                c["category"].as_f64().unwrap_or(f64::NAN),
                                c["count"],
                                check["minimum"]
                            )
                        })
                })
                .collect::<Vec<_>>()
                .join("; ")
        ))
    } else if minimum_data["status"] == "not_met" {
        Some(format!(
            "Micronumerosidade (A.2 a): {n} dados para o mínimo de {}; pressuposto obrigatório não atendido, sem grau candidato.",
            minimum_data["required"]
        ))
    } else {
        class_reason.or_else(|| minimum_data["reason"].as_str().map(String::from))
    };
    json!({"key":"micronumerosity","reference_id":rule["referenceId"],"status":status,"reason":reason,
        "sample_size":n,"minimum_data":minimum_data,"class_minimum":class_minimum,"variables":checks})
}

/// Codes are counted by distinct value; the count of every category sits beside the minimum.
fn class_check(variable: &ClassVariable<'_>, minimum: u64) -> Value {
    let mut sorted: Vec<f64> =
        variable.values.iter().map(|v| if *v == 0.0 { 0.0 } else { *v }).collect();
    sorted.sort_by(f64::total_cmp);
    let mut categories: Vec<(f64, u64)> = Vec::new();
    for value in sorted {
        match categories.last_mut() {
            Some((last, count)) if *last == value => *count += 1,
            _ => categories.push((value, 1)),
        }
    }
    let categories: Vec<_> = categories
        .into_iter()
        .map(|(category, count)| {
            json!({"category":category,"count":count,"status":if count >= minimum {"met"} else {"not_met"}})
        })
        .collect();
    let met = categories.iter().all(|c| c["status"] == "met");
    json!({"variable":variable.key,"representation":variable.representation,"minimum":minimum,
        "status":if met {"met"} else {"not_met"},"categories":categories})
}

#[cfg(test)]
mod tests {
    use super::*;

    fn official() -> Value {
        official_document("2011.v5").unwrap()
    }

    #[test]
    fn class_minimum_bands_cover_the_boundaries() {
        let rule = ClassMinimum::read(&official()).unwrap();
        for (n, expected) in
            [(20, 3), (30, 3), (31, 4), (34, 4), (40, 4), (70, 7), (100, 10), (101, 10), (500, 10)]
        {
            assert_eq!(rule.minimum_for(n).unwrap().1, expected, "n = {n}");
        }
    }

    #[test]
    fn arbitration_field_and_intersection_follow_the_profile() {
        let profile = official();
        let field = ArbitrationRule::read(&profile).unwrap().field(100.0).unwrap();
        assert!((field.low - 85.0).abs() < 1e-9 && (field.high - 115.0).abs() < 1e-9);
        let rule = AdmissibleRule::read(&profile).unwrap();
        let ci = Bounds { low: 90.0, high: 130.0 };
        let market = rule.intersect(field, false, 0.8, Some(ci), None).unwrap();
        assert_eq!((market.low, market.high), (90.0, field.high));
        assert!(rule.intersect(field, true, 0.8, Some(ci), None).unwrap_err().contains("IP"));
        assert!(rule.intersect(field, false, 0.9, Some(ci), None).unwrap_err().contains("80"));
        let far = Bounds { low: 200.0, high: 300.0 };
        assert!(rule.intersect(field, false, 0.8, Some(far), None).unwrap_err().contains("vazia"));
        assert!(ArbitrationRule::read(&profile).unwrap().field(0.0).is_err());
    }

    #[test]
    fn a_profile_without_class_minimum_is_unavailable_not_met() {
        let mut profile = official();
        profile["rules"]["micronumerosity"].as_object_mut().unwrap().remove("classMinimum");
        let variable = ClassVariable {
            key: "d",
            representation: Some("dichotomous"),
            values: vec![0.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0],
        };
        let evidence = micronumerosity(&profile, &[variable], 8);
        assert_eq!(evidence["status"], "unavailable");
        assert!(evidence["reason"].as_str().unwrap().contains("mínimo por classe"));
    }
}
