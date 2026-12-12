//! Evidence derived from a sealed normative profile, never a professional verdict.
use super::models::RegressionRequest;
use crate::normative::{self, AdmissibleRule, ArbitrationRule, Bounds, ClassVariable};
use serde_json::{Value, json};
use std::collections::BTreeMap;

#[derive(
    Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, serde::Serialize, serde::Deserialize,
)]
pub enum FoundationGrade {
    #[serde(rename = "I")]
    One,
    #[serde(rename = "II")]
    Two,
    #[serde(rename = "III")]
    Three,
}
impl FoundationGrade {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::One => "I",
            Self::Two => "II",
            Self::Three => "III",
        }
    }
    pub fn from_code(value: &str) -> Option<Self> {
        match value {
            "I" => Some(Self::One),
            "II" => Some(Self::Two),
            "III" => Some(Self::Three),
            _ => None,
        }
    }
}

pub fn profile(request: &RegressionRequest) -> Result<Value, String> {
    let version =
        request.profile.as_ref().and_then(|p| p["profileVersion"].as_str()).unwrap_or("2011.v3");
    let document = normative::resolve(request.profile_document.as_ref(), version)?;
    if let Some(reference) = &request.profile {
        for key in ["profileId", "profileVersion", "profileHash", "classification"] {
            if reference[key] != document[key] {
                return Err("Referência não corresponde ao perfil selado.".into());
            }
        }
    }
    validate_rules(&document)?;
    Ok(document)
}

fn validate_rules(document: &Value) -> Result<(), String> {
    let rules = &document["rules"];
    let refs = document["references"].as_array().ok_or("Perfil sem referências.")?;
    for rule in [
        &rules["foundation"]["table1"],
        &rules["foundation"]["table2"],
        &rules["precision"],
        &rules["extrapolation"],
    ] {
        if !rule["referenceId"]
            .as_str()
            .is_some_and(|id| refs.iter().any(|r| r["id"].as_str() == Some(id)))
        {
            return Err("Regra sem referência existente no perfil.".into());
        }
    }
    let number = |value: &Value| {
        value
            .as_f64()
            .filter(|n| n.is_finite() && *n >= 0.0)
            .ok_or("Limite numérico inválido no perfil.")
    };
    let items = rules["foundation"]["table1"]["items"].as_array().ok_or("Perfil sem itens.")?;
    if items.len() != 6
        || items
            .iter()
            .filter_map(|item| item["id"].as_str())
            .collect::<std::collections::BTreeSet<_>>()
            .len()
            != 6
    {
        return Err("Perfil deve declarar seis itens únicos de fundamentação.".into());
    }
    for grade in ["III", "II", "I"] {
        if rules["foundation"]["table1"]["pointsByGrade"][grade].as_u64().is_none() {
            return Err("Perfil sem pontuação inteira por grau.".into());
        }
        number(&rules["precision"]["maximumRelativeIntervalWidthPercent"][grade])?;
        let extrap = &rules["extrapolation"]["grades"][grade];
        number(&extrap["maximumIndividualValueVariationPercent"])?;
        if !extrap.get("maximumVariables").is_some_and(|v| v.is_null() || v.as_u64().is_some())
            || !extrap
                .get("maximumSimultaneousValueVariationPercent")
                .is_some_and(|v| v.is_null() || number(v).is_ok())
        {
            return Err("Limites de extrapolação ausentes ou inválidos.".into());
        }
        let framing = &rules["foundation"]["table2"]["grades"][grade];
        if framing["minimumPoints"].as_u64().is_none()
            || !["III", "II", "I"]
                .contains(&framing["mandatoryMinimumGrade"].as_str().unwrap_or(""))
            || !["III", "II", "I"]
                .contains(&framing["otherItemsMinimumGrade"].as_str().unwrap_or(""))
            || framing["mandatoryItems"].as_array().is_none()
        {
            return Err("Regra de enquadramento incompleta.".into());
        }
        for item in items {
            match item["key"].as_str() {
                Some("effective_data_count") => {
                    number(&item["limits"][grade])?;
                }
                Some("regressor_significance" | "model_significance") => {
                    if number(&item["maximum"][grade])? > 1.0 {
                        return Err("Significância fora de [0;1].".into());
                    }
                }
                Some("characterization" | "market_data_identification") => {
                    if item["criteria"][grade].as_str().is_none() {
                        return Err("Critério profissional ausente.".into());
                    }
                }
                Some("extrapolation") => {}
                _ => return Err("Item desconhecido no perfil.".into()),
            }
        }
    }
    let confidence = number(&rules["precision"]["confidenceLevel"])?;
    if !(0.5..1.0).contains(&confidence) {
        return Err("Confiança da precisão inválida.".into());
    }
    number(&rules["extrapolation"]["characteristicFactors"]["lower"])?;
    number(&rules["extrapolation"]["characteristicFactors"]["upper"])?;
    Ok(())
}

pub fn reference(profile: &Value) -> Value {
    json!({"profileId":profile["profileId"],"profileVersion":profile["profileVersion"],"profileHash":profile["profileHash"],"classification":profile["classification"],"edition":profile["edition"],"label":profile["label"]})
}

fn evidence_scalar(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

pub fn precision(projection: &mut Value, profile: &Value, confidence: f64) -> Result<(), String> {
    let rule = &profile["rules"]["precision"];
    let expected = rule["confidenceLevel"].as_f64().ok_or("Perfil sem nível de precisão.")?;
    let width = projection["relative_width"].as_f64();
    let comparable = (confidence - expected).abs() < 1e-12;
    let grade = if comparable {
        width.and_then(|width| {
            ["III", "II", "I"].into_iter().find(|grade| {
                rule["maximumRelativeIntervalWidthPercent"][grade]
                    .as_f64()
                    .is_some_and(|limit| width <= limit)
            })
        })
    } else {
        None
    };
    let reason = if !comparable {
        Some(format!(
            "Precisão exige IC de {}%; a execução usou {}%.",
            expected * 100.0,
            confidence * 100.0
        ))
    } else if width.is_none() {
        Some(
            projection["interval_unavailable_reason"]
                .as_str()
                .unwrap_or("Amplitude indisponível ou estimativa nula.")
                .to_string(),
        )
    } else if grade.is_none() {
        Some("Amplitude excede a última faixa do perfil; justificar com base no diagnóstico de mercado.".into())
    } else {
        None
    };
    projection["precision_grade"] = json!(grade);
    projection["precision_state"] = json!(if grade.is_some() {
        "classified"
    } else if comparable && width.is_some() {
        "not_classifiable"
    } else {
        "unavailable"
    });
    projection["precision_unclassified_reason"] = json!(reason);
    projection["precision_reference_id"] = rule["referenceId"].clone();
    Ok(())
}

/// Publishes the 8.2.1.5 field and the A.10 intervals; anything missing carries its own reason.
pub fn arbitration(projection: &mut Value, profile: &Value, level: f64) {
    let estimate = projection["point_estimate"].as_f64().unwrap_or(f64::NAN);
    let rule = ArbitrationRule::read(profile);
    let field = rule.as_ref().map_err(Clone::clone).and_then(|rule| rule.field(estimate));
    let confidence = Bounds::from_json(&projection["confidence_interval"]);
    let prediction = Bounds::from_json(&projection["prediction_interval"]);
    let admissible = |price: bool| -> Result<Bounds, String> {
        let field = field.clone()?;
        AdmissibleRule::read(profile)?.intersect(field, price, level, confidence, prediction)
    };
    let (market, price) = (admissible(false), admissible(true));
    let mut reasons = serde_json::Map::new();
    for (key, outcome) in
        [("arbitration_interval", &field), ("market_value", &market), ("price", &price)]
    {
        if let Err(reason) = outcome {
            reasons.insert(key.into(), json!(reason));
        }
    }
    let as_json = |outcome: &Result<Bounds, String>| {
        outcome.as_ref().map_or(Value::Null, |bounds| bounds.to_json())
    };
    projection["arbitration_interval"] = as_json(&field);
    projection["admissible_value_interval"] =
        json!({"market_value":as_json(&market),"price":as_json(&price)});
    projection["arbitration"] = json!({
        "maximum_deviation_percent":rule.as_ref().ok().map(|r| r.maximum_deviation_percent),
        "reference_id":profile["rules"]["arbitration"]["referenceId"],
        "admissible_reference_id":profile["rules"]["admissibleValue"]["referenceId"],
        "unavailable_reasons":reasons,
    });
}

pub fn extrapolation(
    projection: &mut Value,
    values: &BTreeMap<String, f64>,
    request: &RegressionRequest,
    profile: &Value,
    estimate: impl Fn(&BTreeMap<String, f64>) -> Result<f64, String>,
) -> Result<(), String> {
    let rule = &profile["rules"]["extrapolation"];
    let lower_factor = rule["characteristicFactors"]["lower"]
        .as_f64()
        .ok_or("Perfil sem limite inferior de extrapolação.")?;
    let upper_factor = rule["characteristicFactors"]["upper"]
        .as_f64()
        .ok_or("Perfil sem limite superior de extrapolação.")?;
    let mut frontier: BTreeMap<_, _> =
        values.iter().map(|(key, value)| (key.clone(), evidence_scalar(*value))).collect();
    let mut details = Vec::new();
    let mut outside_count = 0;
    let mut restrictions_met = true;
    let mut limits_met = true;
    let mut variations = Vec::new();
    let point = projection["point_estimate"].as_f64().ok_or("Projeção sem estimativa.")?;
    for variable in &request.independent_variables {
        let sample: Vec<_> = request.rows.iter().map(|row| row[variable]).collect();
        let minimum = evidence_scalar(sample.iter().copied().fold(f64::INFINITY, f64::min));
        let maximum = evidence_scalar(sample.iter().copied().fold(f64::NEG_INFINITY, f64::max));
        let value = evidence_scalar(values[variable]);
        let outside = value < minimum || value > maximum;
        let representation = request
            .variable_definitions
            .iter()
            .find(|definition| definition["key"].as_str() == Some(variable))
            .and_then(|v| v["representation"].as_str());
        let prohibited = representation.is_some_and(|r| {
            rule["prohibitedRepresentations"]
                .as_array()
                .is_some_and(|items| items.iter().any(|v| v.as_str() == Some(r)))
        });
        let interpolation_prohibited = representation.is_some_and(|r| {
            rule["prohibitedInterpolationRepresentations"]
                .as_array()
                .is_some_and(|items| items.iter().any(|v| v.as_str() == Some(r)))
        });
        let restriction = representation.is_some()
            && !(outside && prohibited || interpolation_prohibited && !sample.contains(&value));
        restrictions_met &= restriction;
        let bound = value.clamp(minimum, maximum);
        let limit = !outside
            || minimum >= 0.0 && value >= lower_factor * minimum && value <= upper_factor * maximum;
        limits_met &= limit;
        let (frontier_value, variation, reason) = if outside {
            outside_count += 1;
            frontier.insert(variable.clone(), bound);
            let mut individual = values.clone();
            individual.insert(variable.clone(), bound);
            match estimate(&individual) {
                Ok(base) if base != 0.0 => {
                    (Some(base), Some((point - base).abs() / base.abs() * 100.0), None)
                }
                Ok(_) => (Some(0.0), None, Some("Valor de fronteira nulo.".to_string())),
                Err(reason) => (None, None, Some(reason)),
            }
        } else {
            (None, None, None)
        };
        if outside {
            variations.push(variation);
        }
        details.push(json!({"variable":variable,"value":value,"sample_minimum":minimum,"sample_maximum":maximum,
            "extrapolated":outside,"direction":if value < minimum {"below"} else if value > maximum {"above"} else {"inside"},
            "representation":representation,"representation_restriction_met":restriction,
                "characteristic_lower_limit":evidence_scalar(lower_factor*minimum),"characteristic_upper_limit":evidence_scalar(upper_factor*maximum),
            "characteristic_limit_met":limit,"frontier_characteristic":outside.then_some(bound),
            "frontier_value":frontier_value,"value_variation_percent":variation,"unavailable_reason":reason,
            "reference_id":rule["referenceId"],"restriction_reference_id":rule["prohibitionReferenceId"]}));
    }
    let simultaneous = if outside_count == 0 {
        None
    } else {
        estimate(&frontier).ok().filter(|v| *v != 0.0).map(|v| (point - v).abs() / v.abs() * 100.0)
    };
    let grade = ["III", "II", "I"].into_iter().find(|grade| {
        let limits = &rule["grades"][grade];
        restrictions_met
            && limits_met
            && limits["maximumVariables"].as_u64().is_none_or(|limit| outside_count <= limit)
            && variations.iter().all(|v| {
                v.is_some_and(|v| {
                    limits["maximumIndividualValueVariationPercent"]
                        .as_f64()
                        .is_some_and(|limit| v <= limit + 1e-10)
                })
            })
            && (outside_count == 0
                || limits["maximumSimultaneousValueVariationPercent"].is_null()
                || simultaneous.is_some_and(|v| {
                    limits["maximumSimultaneousValueVariationPercent"]
                        .as_f64()
                        .is_some_and(|limit| v <= limit + 1e-10)
                }))
    });
    projection["extrapolations"] = json!(details);
    projection["extrapolation_grade"] = json!(grade);
    projection["simultaneous_value_variation_percent"] = json!(simultaneous);
    projection["simultaneous_frontier_values"] = json!(frontier);
    projection["extrapolation_reason"] = json!(if grade.is_some() {
        "Limites do perfil examinados por variável e simultaneamente."
    } else {
        "Limite, representação ou evidência de fronteira não atendido; não recebe grau candidato."
    });
    Ok(())
}

fn significance_grade(value: Option<f64>, maximum: &Value) -> Option<&'static str> {
    value.and_then(|value| {
        ["III", "II", "I"]
            .into_iter()
            .find(|grade| maximum[grade].as_f64().is_some_and(|limit| value <= limit))
    })
}

/// Pt-BR label of a Table 1 item key; unknown keys are returned unchanged.
pub fn item_label(key: &str) -> &str {
    match key {
        "characterization" => "Caracterização do avaliando",
        "effective_data_count" => "Dados efetivamente utilizados",
        "market_data_identification" => "Identificação dos dados de mercado",
        "extrapolation" => "Extrapolação",
        "regressor_significance" => "Significância dos regressores",
        "model_significance" => "Significância global do modelo",
        "adjustment_interval" => "Intervalo admissível de ajuste para o conjunto de fatores",
        other => other,
    }
}

fn decimal(value: &Value) -> String {
    value
        .as_f64()
        .map(|v| ((v * 1e6).round() / 1e6).to_string().replace('.', ","))
        .unwrap_or_else(|| "indisponível".into())
}

fn percent(value: &Value) -> String {
    format!("{}%", decimal(&json!(value.as_f64().map(|v| v * 100.0))))
}

fn criterion_label(code: &str) -> String {
    match code {
        "complete_all_analyzed_variables" => "Completa quanto a todas as variáveis analisadas",
        "complete_model_variables" => "Completa quanto às variáveis utilizadas no modelo",
        "paradigm_situation" => "Adoção de situação paradigma",
        "all_analyzed_data_variables_photo_and_locally_observed_characteristics" => {
            "Todos os dados e variáveis analisados, com fotografia e características observadas no local pelo autor do laudo"
        }
        "all_analyzed_data_variables" => "Todos os dados e variáveis analisados na modelagem",
        "effectively_used_data_variables" => "Dados e variáveis efetivamente utilizados no modelo",
        other => other,
    }
    .to_string()
}

fn extrapolation_requirement(rule: &Value, grade: &str) -> String {
    let limits = &rule["grades"][grade];
    if limits["maximumVariables"].as_u64() == Some(0) {
        return "Extrapolação não admitida.".into();
    }
    let variables = limits["maximumVariables"]
        .as_u64()
        .map_or("qualquer número de variáveis".to_string(), |n| format!("até {n} variável(is)"));
    let mut text = format!(
        "Admitida para {variables}, com características entre {} × o mínimo e {} × o máximo amostral; variação individual até {}%",
        decimal(&rule["characteristicFactors"]["lower"]),
        decimal(&rule["characteristicFactors"]["upper"]),
        decimal(&limits["maximumIndividualValueVariationPercent"])
    );
    if limits["maximumSimultaneousValueVariationPercent"].is_number() {
        text.push_str(&format!(
            "; variação simultânea até {}%",
            decimal(&limits["maximumSimultaneousValueVariationPercent"])
        ));
    }
    text.push('.');
    text
}

/// Pt-BR explanation of what each grade demands, derived only from the sealed profile.
fn requirement_by_grade(item: &Value, profile: &Value, required: &Value) -> Value {
    let mut output = json!({});
    for grade in ["III", "II", "I"] {
        output[grade] = json!(match item["key"].as_str() {
            Some("characterization" | "market_data_identification") => {
                criterion_label(item["criteria"][grade].as_str().unwrap_or_default())
            }
            Some("effective_data_count") => format!(
                "Ao menos {} dados efetivamente utilizados ({} × (k + 1)).",
                decimal(&required[grade]),
                decimal(&item["limits"][grade])
            ),
            Some("extrapolation") => {
                extrapolation_requirement(&profile["rules"]["extrapolation"], grade)
            }
            Some("regressor_significance") => format!(
                "Maior valor-p dos regressores (bicaudal) até {}.",
                percent(&item["maximum"][grade])
            ),
            Some("model_significance") => format!(
                "Valor-p do teste F de significância global até {}.",
                percent(&item["maximum"][grade])
            ),
            _ => String::new(),
        });
    }
    output
}

pub fn items(
    request: &RegressionRequest,
    profile: &Value,
    projection: &Value,
    p_values: &BTreeMap<String, Option<f64>>,
    model_p: Option<f64>,
) -> Result<Vec<Value>, String> {
    let table = &profile["rules"]["foundation"]["table1"];
    table["items"]
        .as_array()
        .ok_or("Perfil sem itens de fundamentação.")?
        .iter()
        .map(|item| {
            let mut output = item.clone();
            let mut observed = Value::Null;
            let grade = match item["key"].as_str() {
                Some("characterization" | "market_data_identification") => None,
                Some("effective_data_count") => {
                    observed = json!(request.rows.len());
                    let mut required = json!({});
                    for grade in ["III", "II", "I"] {
                        required[grade] = json!(
                            item["limits"][grade].as_f64().ok_or("Perfil sem mínimo amostral.")?
                                * (request.independent_variables.len() + 1) as f64
                        );
                    }
                    output["required_by_grade"] = required.clone();
                    ["III", "II", "I"].into_iter().find(|grade| {
                        request.rows.len() as f64 >= required[grade].as_f64().unwrap()
                    })
                }
                Some("extrapolation") => {
                    observed = json!(projection["extrapolations"].as_array().map_or(0, |rows| {
                        rows.iter().filter(|r| r["extrapolated"] == true).count()
                    }));
                    projection["extrapolation_grade"]
                        .as_str()
                        .and_then(|grade| ["III", "II", "I"].into_iter().find(|g| *g == grade))
                }
                Some("regressor_significance") => {
                    let values: Vec<_> = request
                        .independent_variables
                        .iter()
                        .map(|v| p_values.get(v).copied().flatten())
                        .collect();
                    let maximum = if values.iter().all(Option::is_some) {
                        values.into_iter().flatten().reduce(f64::max)
                    } else {
                        None
                    };
                    observed = json!(maximum);
                    significance_grade(maximum, &item["maximum"])
                }
                Some("model_significance") => {
                    observed = json!(model_p);
                    significance_grade(model_p, &item["maximum"])
                }
                _ => return Err("Item de fundamentação não implementado neste motor.".into()),
            };
            let professional = item["evaluation"] == "professional";
            output["candidate_grade"] = json!(grade);
            output["status"] = json!(if professional {
                "professional"
            } else if grade.is_some() {
                "met"
            } else {
                "unavailable_or_not_met"
            });
            output["observed"] = observed;
            output["requirement_by_grade"] = requirement_by_grade(
                item,
                profile,
                output.get("required_by_grade").unwrap_or(&Value::Null),
            );
            output["reference_id"] = table["referenceId"].clone();
            output["points"] = grade.map(|g| table["pointsByGrade"][g].clone()).unwrap_or(json!(0));
            Ok(output)
        })
        .collect()
}

/// Reuses the same Table 2 for the candidate and the recorded professional decision.
pub fn foundation(profile: &Value, items: &[Value]) -> Value {
    let rules = &profile["rules"]["foundation"];
    foundation_by_tables(&rules["table1"], &rules["table2"], items)
}

/// Points and grade of judged items by any pair of foundation tables of the profile: the items
/// table gives the points, and the framing table the minimum points, mandatory items and minimums.
pub fn foundation_by_tables(items_table: &Value, table: &Value, items: &[Value]) -> Value {
    let points: u64 = items
        .iter()
        .filter_map(|item| item["candidate_grade"].as_str())
        .filter_map(|g| items_table["pointsByGrade"][g].as_u64())
        .sum();
    let grade = ["III", "II", "I"].into_iter().find(|grade| {
        let rule = &table["grades"][grade];
        points >= rule["minimumPoints"].as_u64().unwrap_or(u64::MAX)
            && items.iter().all(|item| {
                let mandatory =
                    rule["mandatoryItems"].as_array().is_some_and(|ids| ids.contains(&item["id"]));
                let minimum = if mandatory {
                    &rule["mandatoryMinimumGrade"]
                } else {
                    &rule["otherItemsMinimumGrade"]
                };
                item["candidate_grade"].as_str().is_some_and(|g| {
                    minimum.as_str().is_some_and(|minimum| {
                        FoundationGrade::from_code(g) >= FoundationGrade::from_code(minimum)
                    })
                })
            })
    });
    json!({"candidate_grade":grade,"points":points,"is_final":false,"reference_id":table["referenceId"],"items":items,
        "pending_additional_requirements":grade.filter(|g| *g == "III").map(|_| table["grades"]["III"]["additionalRequirements"].clone()),
        "missing_professional_items":items.iter().filter(|i| i["evaluation"] == "professional" && i["candidate_grade"].is_null()).map(|i| i["id"].clone()).collect::<Vec<_>>()})
}

pub fn compliance(
    request: &RegressionRequest,
    profile: &Value,
    projections: &[Value],
    p_values: &BTreeMap<String, Option<f64>>,
    model_p: Option<f64>,
    robust: &Value,
) -> Result<Value, String> {
    let micronumerosity = micronumerosity(request, profile);
    let mut subjects = Vec::new();
    for projection in projections {
        let items = items(request, profile, projection, p_values, model_p)?;
        let mut framed = foundation(profile, &items);
        let possible_items: Vec<_> = items
            .iter()
            .map(|item| {
                let mut possible = item.clone();
                if possible["evaluation"] == "professional" {
                    possible["candidate_grade"] = json!("III");
                }
                possible
            })
            .collect();
        let ceiling = foundation(profile, &possible_items);
        framed["automatic_foundation_ceiling"] = ceiling["candidate_grade"].clone();
        framed["maximum_possible_points"] = ceiling["points"].clone();
        framed["subject_property_id"] = projection["subject_property_id"].clone();
        framed["precision"] = json!({"grade":projection["precision_grade"],"state":projection["precision_state"],"reason":projection["precision_unclassified_reason"],"reference_id":projection["precision_reference_id"],"relative_width":projection["relative_width"],"confidence_level":request.confidence_level});
        // A violated mandatory assumption withdraws the candidate grade (ADR 0028).
        if micronumerosity["status"] == "not_met" {
            framed["candidate_grade"] = Value::Null;
            framed["automatic_foundation_ceiling"] = Value::Null;
            framed["pending_additional_requirements"] = Value::Null;
            framed["candidate_unavailable_reason"] = micronumerosity["reason"].clone();
        }
        framed["micronumerosity"] = micronumerosity.clone();
        subjects.push(framed);
    }
    let regressor_rule = profile["rules"]["foundation"]["table1"]["items"]
        .as_array()
        .and_then(|items| items.iter().find(|item| item["key"] == "regressor_significance"))
        .ok_or("Perfil sem regra de significância.")?;
    let estimator = robust["referenceEstimator"].as_str().unwrap_or("HC3");
    let comparisons: Vec<_> = request.independent_variables.iter().map(|variable| {
        let classic = p_values.get(variable).copied().flatten();
        let robust = robust["estimators"][estimator]["coefficients"][variable]["pValue"].as_f64();
        let status = if classic.is_none() || robust.is_none() { "inconclusive" } else if significance_grade(classic, &regressor_rule["maximum"]) == significance_grade(robust, &regressor_rule["maximum"]) {"agreement"} else {"divergence"};
        json!({"variable":variable,"classical_p_value":classic,"robust_p_value":robust,"status":status})
    }).collect();
    // The engine does not publish a robust global F test; absence is not agreement.
    let mut robust_comparison = json!({"estimator":estimator,"basis":"statistical_policy_not_normative","items":comparisons,"model_status":"inconclusive",
        "model_reason":"Teste global robusto não executado; conferência profissional do item 6 necessária.",
        "status":if comparisons.iter().any(|c| c["status"] == "divergence") {"divergence"} else {"inconclusive"},"requires_professional_review":true});
    if request.diagnostics_contract.is_some() {
        joint_comparison(
            &mut robust_comparison,
            profile,
            robust,
            estimator,
            model_p,
            regressor_rule,
        )?;
    }
    Ok(
        json!({"profile":reference(profile),"is_final":false,"overall_grade":null,"classification":"candidate","pending_professional_review":true,
        "subjects":subjects,"robust_comparison":robust_comparison,
        "normative_warning":"Evidência e enquadramento candidato não constituem homologação ou claim."}),
    )
}

/// A.2 a over the active sample: only code representations declared by the profile are counted.
fn micronumerosity(request: &RegressionRequest, profile: &Value) -> Value {
    let variables: Vec<_> = request
        .independent_variables
        .iter()
        .map(|key| ClassVariable {
            key,
            representation: request
                .variable_definitions
                .iter()
                .find(|definition| definition["key"].as_str() == Some(key))
                .and_then(|definition| definition["representation"].as_str()),
            values: request.rows.iter().filter_map(|row| row.get(key).copied()).collect(),
        })
        .collect();
    normative::micronumerosity(profile, &variables, request.rows.len())
}

/// Confronts the classical F with the robust Wald F of the reference estimator under the
/// profile's own grade limits; absence of either reading is inconclusive, never agreement.
fn joint_comparison(
    comparison: &mut Value,
    profile: &Value,
    robust: &Value,
    estimator: &str,
    model_p: Option<f64>,
    regressor_rule: &Value,
) -> Result<(), String> {
    let model_rule = profile["rules"]["foundation"]["table1"]["items"]
        .as_array()
        .and_then(|items| items.iter().find(|item| item["key"] == "model_significance"))
        .ok_or("Perfil sem regra de significância global.")?;
    let joint = &robust["estimators"][estimator]["jointTest"];
    let robust_p = joint["pValue"].as_f64();
    let classical_grade = significance_grade(model_p, &model_rule["maximum"]);
    let robust_grade = significance_grade(robust_p, &model_rule["maximum"]);
    let model_status = if model_p.is_none() || robust_p.is_none() {
        "inconclusive"
    } else if classical_grade == robust_grade {
        "agreement"
    } else {
        "divergence"
    };
    comparison["model_status"] = json!(model_status);
    comparison["model_reason"] = if model_status == "inconclusive" {
        joint.get("reason").cloned().filter(Value::is_string).unwrap_or_else(|| {
            json!("Leitura global clássica ou robusta indisponível; ausência não significa concordância.")
        })
    } else {
        Value::Null
    };
    comparison["model"] = json!({"classical_p_value":model_p,"robust_p_value":robust_p,"classical_grade":classical_grade,"robust_grade":robust_grade,
      "maximum_by_grade":model_rule["maximum"],"comparison":"p <= maximum_by_grade","status":model_status,"classification":"conditional_comparison","qualification":"not_established_by_calculation"});
    let items = comparison["items"].as_array_mut().expect("comparisons");
    for item in items.iter_mut() {
        item["classical_grade"] = json!(significance_grade(
            item["classical_p_value"].as_f64(),
            &regressor_rule["maximum"]
        ));
        item["robust_grade"] =
            json!(significance_grade(item["robust_p_value"].as_f64(), &regressor_rule["maximum"]));
        item["maximum_by_grade"] = regressor_rule["maximum"].clone();
    }
    let status = if model_status == "divergence"
        || items.iter().any(|item| item["status"] == "divergence")
    {
        "divergence"
    } else if model_status == "inconclusive"
        || items.iter().any(|item| item["status"] == "inconclusive")
    {
        "inconclusive"
    } else {
        "agreement"
    };
    comparison["status"] = json!(status);
    Ok(())
}

pub fn autocorrelation(
    request: &RegressionRequest,
    element_ids: &[String],
    fitted: &[f64],
    residuals: &[f64],
) -> Value {
    let order = super::sanitation::fitted_order(fitted);
    json!({"name":"Autocorrelação residual","statistic":null,"p_value":null,"status":"manual","execution_status":"skipped",
        "unavailable_reason":"Sem teste inferencial de autocorrelação executado; a análise gráfica e seu veredicto devem ser registrados pelo profissional.",
        "message":"Analisar os resíduos pré-ordenados pelos valores ajustados e, quando pertinente, por regressoras possivelmente causadoras do problema (A.2.1.4).",
        "details":{"reference_id":"NBR2-A.2.1.4","ordering":"fitted_values_ascending","declared_ordering":request.autocorrelation_ordering,
            "ordered_residuals":order.iter().map(|i|json!({"position":i+1,"element_id":element_ids[*i],"fitted":fitted[*i],"residual":residuals[*i]})).collect::<Vec<_>>()}})
}
