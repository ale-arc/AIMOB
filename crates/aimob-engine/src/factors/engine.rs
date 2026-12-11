//! Factor homogenization engine, iterative sanitation trail, and normative compliance framing.
//!
//! Implements NBR 14653-2:2011 additive factor treatment:
//! $V_{\text{hom}} = V_{\text{obs}} \times F_{\text{oferta}} \times [1 + \sum (F_i - 1)]$.

use std::collections::{BTreeMap, HashSet};

use super::math::{interval_margin, mean_and_deviation, normal_ppf};
use super::models::{
    ElementHomogenization, FactorContribution, FactorDiagnostic, FactorElement,
    FactorNormativeCheck, FactorSetElementFraming, FactorSetFraming, FactorTreatmentCompliance,
    FactorTreatmentRequest, FactorTreatmentResult, FoundationFraming, Interval, SanitationChoice,
    SanitationRound, SanitationTrail, SubjectCharacterization, SubjectKind,
};
use crate::linear::math::standard_normal_cdf;

const MINIMUM_ACTIVE_ELEMENTS: usize = 3;

#[derive(Debug)]
pub enum FactorEngineError {
    Validation(String),
    Math(String),
    O2ParityForbidden(String),
}

impl std::fmt::Display for FactorEngineError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Validation(msg) => write!(f, "{msg}"),
            Self::Math(msg) => write!(f, "Erro de cálculo estatístico: {msg}"),
            Self::O2ParityForbidden(msg) => write!(f, "Paridade O2 proibida: {msg}"),
        }
    }
}

impl std::error::Error for FactorEngineError {}
pub use super::validation::validate_request;

fn homogenize_element(element: &FactorElement, offer_factor: f64) -> ElementHomogenization {
    let mut contributions = Vec::new();
    let mut contribution_sum = 0.0;
    for factor in &element.factors {
        let departure = factor.value - 1.0;
        contributions.push(FactorContribution {
            name: factor.name.clone(),
            value: factor.value,
            contribution: departure,
            source_id: factor.source_id.clone(),
        });
        contribution_sum += departure;
    }
    let adjustment_multiplier = 1.0 + contribution_sum;
    let homogenized_unit_price = element.observed_unit_price * offer_factor * adjustment_multiplier;

    ElementHomogenization {
        id: element.id.clone(),
        observed_unit_price: element.observed_unit_price,
        contributions,
        contribution_sum,
        adjustment_multiplier,
        offer_factor,
        homogenized_unit_price,
    }
}

fn format_g(val: f64) -> String {
    let s = format!("{val:.6}");
    let trimmed = s.trim_end_matches('0').trim_end_matches('.');
    trimmed.to_string()
}

fn sanitize(homogenized: &[ElementHomogenization], choice: &SanitationChoice) -> SanitationTrail {
    let mut active: Vec<String> = homogenized.iter().map(|e| e.id.clone()).collect();
    let price_map: BTreeMap<String, f64> =
        homogenized.iter().map(|e| (e.id.clone(), e.homogenized_unit_price)).collect();
    let mut excluded = Vec::new();
    let mut rounds = Vec::new();
    let stopped_by;

    loop {
        if active.len() <= MINIMUM_ACTIVE_ELEMENTS {
            stopped_by = "minimum_sample_reached".to_string();
            break;
        }

        let active_prices: Vec<f64> = active.iter().map(|id| price_map[id]).collect();
        let (mean, standard_deviation) = match mean_and_deviation(&active_prices) {
            Some((m, s)) => (m, s),
            None => {
                stopped_by = "criterion_unavailable".to_string();
                break;
            }
        };

        // Candidate is farthest from mean. If tie, max_by preserves first occurrence.
        let mut best_id = active[0].clone();
        let mut max_dist = (price_map[&best_id] - mean).abs();
        for id in active.iter().skip(1) {
            let dist = (price_map[id] - mean).abs();
            if dist > max_dist {
                max_dist = dist;
                best_id = id.clone();
            }
        }
        let candidate_id = best_id;
        let candidate_deviation = max_dist;

        let (statistic, threshold, removes, reason) = match choice.criterion.as_str() {
            "mean_confidence_interval" => {
                if standard_deviation == 0.0 {
                    rounds.push(SanitationRound {
                        round: rounds.len() + 1,
                        active_element_ids: active.clone(),
                        mean,
                        standard_deviation,
                        candidate_element_id: candidate_id,
                        candidate_deviation,
                        statistic: None,
                        threshold: None,
                        decision: "retained".to_string(),
                        reason: "A família declarada não é avaliável sobre esta amostra ativa."
                            .to_string(),
                    });
                    stopped_by = "criterion_unavailable".to_string();
                    break;
                }
                let conf = choice.confidence_level.unwrap_or(0.80);
                let margin = interval_margin(standard_deviation, active.len(), conf);
                let rem = candidate_deviation > margin;
                let r = format!(
                    "Afastamento {} contra a semiamplitude {} do intervalo de {:.0}% da média.",
                    format_g(candidate_deviation),
                    format_g(margin),
                    conf * 100.0
                );
                (Some(candidate_deviation), Some(margin), rem, r)
            }
            "chauvenet" => {
                if standard_deviation == 0.0 || !standard_deviation.is_finite() {
                    rounds.push(SanitationRound {
                        round: rounds.len() + 1,
                        active_element_ids: active.clone(),
                        mean,
                        standard_deviation,
                        candidate_element_id: candidate_id,
                        candidate_deviation,
                        statistic: None,
                        threshold: None,
                        decision: "retained".to_string(),
                        reason: "A família declarada não é avaliável sobre esta amostra ativa."
                            .to_string(),
                    });
                    stopped_by = "criterion_unavailable".to_string();
                    break;
                }
                let n = active.len() as f64;
                let max_expected = 0.5;
                let critical_z = normal_ppf(1.0 - max_expected / (2.0 * n));
                let z_score = candidate_deviation / standard_deviation;
                let rem = z_score > critical_z;
                let sf = 1.0 - standard_normal_cdf(z_score.abs());
                let expected_occurrences = 2.0 * n * sf;
                let r = if rem {
                    format!(
                        "Critério de Chauvenet sobre {} elementos: 1 sinalizado(s), escore crítico {}. O candidato está entre os sinalizados.",
                        active.len(),
                        format_g(critical_z)
                    )
                } else {
                    format!(
                        "Critério de Chauvenet sobre {} elementos: 0 sinalizado(s), escore crítico {}. O candidato não foi sinalizado, e o saneamento para.",
                        active.len(),
                        format_g(critical_z)
                    )
                };
                (Some(expected_occurrences), Some(critical_z), rem, r)
            }
            _ => (None, None, false, "Critério desconhecido".to_string()),
        };

        rounds.push(SanitationRound {
            round: rounds.len() + 1,
            active_element_ids: active.clone(),
            mean,
            standard_deviation,
            candidate_element_id: candidate_id.clone(),
            candidate_deviation,
            statistic,
            threshold,
            decision: if removes { "removed".to_string() } else { "retained".to_string() },
            reason,
        });

        if !removes {
            stopped_by = "criterion_retained_the_candidate".to_string();
            break;
        }

        active.retain(|id| id != &candidate_id);
        excluded.push(candidate_id);
    }

    SanitationTrail {
        criterion: choice.criterion.clone(),
        confidence_level: choice.confidence_level,
        rounds,
        excluded_element_ids: excluded,
        stopped_by,
    }
}

fn build_diagnostics(
    elements: &[ElementHomogenization],
    trail: &SanitationTrail,
    offer_factor: &super::models::OfferFactor,
    unavailable_reasons: &BTreeMap<String, String>,
) -> BTreeMap<String, FactorDiagnostic> {
    let mut diag = BTreeMap::new();

    // 1. factor_limits diagnostic
    let mut breaches = Vec::new();
    for el in elements {
        for c in &el.contributions {
            if c.value < 0.5 || c.value > 2.0 {
                breaches.push(serde_json::json!({
                    "element_id": el.id,
                    "factor": c.name,
                    "value": c.value
                }));
            }
        }
    }
    let breaches_count = breaches.len();
    diag.insert(
        "factor_limits".to_string(),
        FactorDiagnostic {
            name: "factor_limits".to_string(),
            statistic: None,
            p_value: None,
            status: if breaches_count > 0 { "warning".to_string() } else { "met".to_string() },
            execution_status: "completed".to_string(),
            message: if breaches_count > 0 {
                format!("{breaches_count} fator(es) fora do intervalo declarado pelo perfil.")
            } else {
                "Todo fator declarado cabe no intervalo que o perfil declara.".to_string()
            },
            details: serde_json::json!({
                "admitted_bases": ["appraised_property", "paradigm_situation"],
                "bounds_inclusive": true,
                "bounds_inclusive_prescribed": false,
                "breaches": breaches,
                "consequence_prescribed": false,
                "lower": 0.5,
                "nature": "definitional",
                "reference_id": "NBR2-B.2.2",
                "upper": 2.0
            }),
        },
    );

    // 2. offer_factor diagnostic
    let neutral = offer_factor.value == 1.0;
    diag.insert(
        "offer_factor".to_string(),
        FactorDiagnostic {
            name: "offer_factor".to_string(),
            statistic: Some(offer_factor.value),
            p_value: None,
            status: if neutral { "manual".to_string() } else { "met".to_string() },
            execution_status: "completed".to_string(),
            message: if neutral {
                "Fator oferta neutro: o perfil exige considerar a superestimação do preço de oferta, e adotar 1,00 é decisão profissional a revisar.".to_string()
            } else {
                "Fator oferta declarado com justificativa.".to_string()
            },
            details: serde_json::json!({
                "justification": offer_factor.justification,
                "reference_id": "NBR2-8.2.1.3.5",
                "requirement": "consider_offer_price_overestimation",
                "value_prescribed": false
            }),
        },
    );

    // 3. sanitation diagnostic
    let (san_status, san_exec_status, san_msg) = if trail.stopped_by == "criterion_unavailable" {
        (
            "manual",
            "unavailable",
            "A amostra ativa não possui dispersão, e o critério declarado não é avaliável."
                .to_string(),
        )
    } else if trail.rounds.is_empty() {
        (
            "manual",
            "skipped",
            "A amostra ativa está no piso de três elementos: nenhuma retirada preservaria a reavaliação que a norma exige.".to_string(),
        )
    } else if !trail.excluded_element_ids.is_empty() {
        (
            "warning",
            "completed",
            format!(
                "{} elemento(s) retirado(s) pelo critério declarado.",
                trail.excluded_element_ids.len()
            ),
        )
    } else {
        ("met", "completed", "O critério declarado manteve toda a amostra.".to_string())
    };

    diag.insert(
        "sanitation".to_string(),
        FactorDiagnostic {
            name: "sanitation".to_string(),
            statistic: None,
            p_value: None,
            status: san_status.to_string(),
            execution_status: san_exec_status.to_string(),
            message: san_msg,
            details: serde_json::json!({
                "criterion": trail.criterion,
                "excluded_element_ids": trail.excluded_element_ids,
                "reference_id": "NBR2-B.3",
                "stopped_by": trail.stopped_by
            }),
        },
    );

    // 4. numeric_availability diagnostic
    if !unavailable_reasons.is_empty() {
        let unav_keys: Vec<String> = unavailable_reasons.keys().cloned().collect();
        diag.insert(
            "numeric_availability".to_string(),
            FactorDiagnostic {
                name: "numeric_availability".to_string(),
                statistic: None,
                p_value: None,
                status: "warning".to_string(),
                execution_status: "unavailable".to_string(),
                message: "Um ou mais valores não são computáveis para esta amostra; indisponível nunca é zero e cada ausência tem a razão registrada.".to_string(),
                details: serde_json::json!({
                    "reasons": unavailable_reasons,
                    "unavailable": unav_keys
                }),
            },
        );
    }

    diag
}

/// The sealed profile the reference names, as the regression resolves it: the embedded official
/// document or a verifiable custom one, whose identity must match the published reference.
fn sealed_profile(req: &FactorTreatmentRequest) -> Result<serde_json::Value, FactorEngineError> {
    crate::normative::resolve_reference(&req.profile, req.profile_document.as_ref())
        .map_err(FactorEngineError::Validation)
}

pub fn execute_factor_treatment(
    req: &FactorTreatmentRequest,
    input_hash: String,
) -> Result<FactorTreatmentResult, FactorEngineError> {
    validate_request(req)?;
    let profile = sealed_profile(req)?;
    let arbitration =
        crate::normative::ArbitrationRule::read(&profile).map_err(FactorEngineError::Validation)?;

    // 1. Homogenization
    let elements: Vec<ElementHomogenization> =
        req.elements.iter().map(|el| homogenize_element(el, req.offer_factor.value)).collect();

    // 2. Sanitation
    let sanitation = sanitize(&elements, &req.sanitation);

    // 3. Active elements
    let excluded_set: HashSet<&str> =
        sanitation.excluded_element_ids.iter().map(|s| s.as_str()).collect();
    let active_elements: Vec<&ElementHomogenization> =
        elements.iter().filter(|el| !excluded_set.contains(el.id.as_str())).collect();
    let active_element_ids: Vec<String> = active_elements.iter().map(|el| el.id.clone()).collect();

    let active_prices: Vec<f64> =
        active_elements.iter().map(|el| el.homogenized_unit_price).collect();
    let (mean, standard_deviation) = mean_and_deviation(&active_prices).unwrap_or((0.0, 0.0));

    let confidence_level = 0.80;
    let margin = interval_margin(standard_deviation, active_elements.len(), confidence_level);
    let mean_confidence_interval = Interval { low: mean - margin, high: mean + margin };

    // 4. Characterization
    let is_paradigm = req.subject.kind == SubjectKind::ParadigmSituation;
    let characterization = SubjectCharacterization {
        kind: if is_paradigm {
            "paradigm_situation".to_string()
        } else {
            "appraised_property".to_string()
        },
        table3_item_id: "1".to_string(),
        foundation_grade_ceiling: if is_paradigm { Some("I".to_string()) } else { None },
        reason: if is_paradigm {
            "Situação paradigma declarada: o item de caracterização não alcança grau acima do Grau I no perfil vigente.".to_string()
        } else {
            "Avaliando real: o item de caracterização é avaliação profissional.".to_string()
        },
    };

    // 5. Compliance framing
    let classifiable = mean > 0.0;
    let sample_size = active_elements.len();
    let data_grade = if sample_size >= 12 {
        Some("III".to_string())
    } else if sample_size >= 5 {
        Some("II".to_string())
    } else if sample_size >= 3 {
        Some("I".to_string())
    } else {
        None
    };

    // Table 3 Item 4: Factor set framing
    let small_sample_override = sample_size < 5;
    let intervals: BTreeMap<&str, (f64, f64)> = if small_sample_override {
        BTreeMap::from([("III", (0.8, 1.25)), ("II", (0.8, 1.25)), ("I", (0.8, 1.25))])
    } else {
        BTreeMap::from([("III", (0.8, 1.25)), ("II", (0.5, 2.0)), ("I", (0.4, 2.5))])
    };

    let mut element_framings = Vec::new();
    let mut outside_element_ids = Vec::new();
    for el in &active_elements {
        let mult = el.adjustment_multiplier;
        let grade = if mult >= intervals["III"].0 && mult <= intervals["III"].1 {
            Some("III".to_string())
        } else if mult >= intervals["II"].0 && mult <= intervals["II"].1 {
            Some("II".to_string())
        } else if mult >= intervals["I"].0 && mult <= intervals["I"].1 {
            Some("I".to_string())
        } else {
            None
        };
        if grade.is_none() {
            outside_element_ids.push(el.id.clone());
        }
        element_framings.push(FactorSetElementFraming {
            element_id: el.id.clone(),
            adjustment_multiplier: mult,
            grade,
        });
    }

    let factor_set_grade = if !outside_element_ids.is_empty() {
        None
    } else {
        let grades: Vec<&str> =
            element_framings.iter().filter_map(|f| f.grade.as_deref()).collect();
        if grades.contains(&"I") {
            Some("I".to_string())
        } else if grades.contains(&"II") {
            Some("II".to_string())
        } else if grades.iter().all(|g| *g == "III") && !grades.is_empty() {
            Some("III".to_string())
        } else {
            None
        }
    };

    let factor_set = FactorSetFraming {
        grade: factor_set_grade.clone(),
        interval_source: if small_sample_override {
            "small_sample_override".to_string()
        } else {
            "grade_intervals".to_string()
        },
        interval: factor_set_grade.as_ref().map(|g| {
            let (low, high) = intervals[g.as_str()];
            Interval { low, high }
        }),
        elements: element_framings,
        outside_element_ids,
    };

    // Attainable ceiling of Table 4
    let automatic_foundation_ceiling = if let (Some(d_g), Some(f_g)) =
        (data_grade.as_deref(), factor_set.grade.as_deref())
    {
        let rank = |g: &str| match g {
            "III" => 3,
            "II" => 2,
            "I" => 1,
            _ => 0,
        };
        let c_rank = if is_paradigm { 1 } else { 3 };
        let m_rank = 3; // optimistic assumption for market data identification

        // Grade III check: minPoints = 10, mandatoryItems: ["2", "4"] >= "III", other >= "II"
        let points_iii = rank(d_g) + rank(f_g) + c_rank + m_rank;
        if points_iii >= 10 && rank(d_g) >= 3 && rank(f_g) >= 3 && c_rank >= 2 && m_rank >= 2 {
            Some("III".to_string())
        } else {
            // Grade II check: minPoints = 6, mandatoryItems: ["2", "4"] >= "II", other >= "I"
            let points_ii = rank(d_g) + rank(f_g) + c_rank + m_rank;
            if points_ii >= 6 && rank(d_g) >= 2 && rank(f_g) >= 2 && c_rank >= 1 && m_rank >= 1 {
                Some("II".to_string())
            } else if points_ii >= 4
                && rank(d_g) >= 1
                && rank(f_g) >= 1
                && c_rank >= 1
                && m_rank >= 1
            {
                Some("I".to_string())
            } else {
                None
            }
        }
    } else {
        None
    };

    // Precision classification (Table 5)
    let (precision_grade, precision_state, precision_unclassified_reason, relative_width) =
        if classifiable {
            let width =
                ((mean_confidence_interval.high - mean_confidence_interval.low) / mean) * 100.0;
            let width_rounded = (width * 1e8).round() / 1e8;
            let validation = FactorEngineError::Validation;
            match crate::normative::precision_grade(&profile, width).map_err(validation)? {
                Some(grade) => (
                    Some(grade.to_string()),
                    Some("classified".to_string()),
                    None,
                    Some(width_rounded),
                ),
                None => {
                    let limit = crate::normative::precision_last_limit(&profile)
                        .map_err(FactorEngineError::Validation)?;
                    (
                        None,
                        Some("not_classifiable".to_string()),
                        Some(format!(
                            "a amplitude relativa de {width:.2}% ultrapassa o limite de {limit}% do Grau I, e a Tabela 5 não classifica a precisão acima dele"
                        )),
                        Some(width_rounded),
                    )
                }
            }
        } else {
            (None, None, None, None)
        };

    // Arbitration interval and admissible interval
    let arbitration_interval = if classifiable {
        arbitration.field(mean).ok().map(|field| Interval { low: field.low, high: field.high })
    } else {
        None
    };

    let admissible_value_interval = if let Some(ref arb) = arbitration_interval {
        let low = arb.low.max(mean_confidence_interval.low);
        let high = arb.high.min(mean_confidence_interval.high);
        if low <= high { Some(Interval { low, high }) } else { None }
    } else {
        None
    };

    // Unavailable reasons
    let mut unavailable_reasons = BTreeMap::new();
    if sanitation.stopped_by == "criterion_unavailable" {
        unavailable_reasons.insert(
            "sanitation_statistic".to_string(),
            "o desvio-padrão da amostra ativa é nulo, e o escore do critério não é avaliável"
                .to_string(),
        );
    }
    if !classifiable {
        let msg = "a estimativa central não é positiva, e nenhuma proporção sobre ela é computável";
        unavailable_reasons.insert("precision_grade".to_string(), msg.to_string());
        unavailable_reasons.insert("interval_relative_width".to_string(), msg.to_string());
        unavailable_reasons.insert("arbitration_interval".to_string(), msg.to_string());
        unavailable_reasons.insert("admissible_value_interval".to_string(), msg.to_string());
    } else if admissible_value_interval.is_none() {
        unavailable_reasons.insert(
            "admissible_value_interval".to_string(),
            "o campo de arbítrio não intercepta o intervalo de confiança da média".to_string(),
        );
    }

    // Diagnostics
    let diagnostics =
        build_diagnostics(&elements, &sanitation, &req.offer_factor, &unavailable_reasons);

    // Checks list
    let mut checks = Vec::new();

    // Check 1: table3-characterization
    checks.push(FactorNormativeCheck {
        id: "table3-characterization".to_string(),
        label: "Caracterização do avaliando".to_string(),
        reference: "NBR 14653-2:2011 — Tabela 3, item 1".to_string(),
        reference_id: "NBR2-9.2.2-T3".to_string(),
        status: if is_paradigm { "met".to_string() } else { "manual".to_string() },
        impact: "foundation".to_string(),
        message: if is_paradigm {
            "Situação paradigma declarada: o item alcança o Grau I, e não mais.".to_string()
        } else {
            "O profissional deve declarar quão completa é a caracterização do avaliando."
                .to_string()
        },
        group: "table3".to_string(),
        item_id: Some("1".to_string()),
        candidate_grade: if is_paradigm { Some("I".to_string()) } else { None },
    });

    // Check 2: table3-effective-data-count
    checks.push(FactorNormativeCheck {
        id: "table3-effective-data-count".to_string(),
        label: "Quantidade efetiva de dados".to_string(),
        reference: "NBR 14653-2:2011 — Tabela 3, item 2".to_string(),
        reference_id: "NBR2-9.2.2-T3".to_string(),
        status: if data_grade.is_some() { "met".to_string() } else { "blocked".to_string() },
        impact: "foundation".to_string(),
        message: format!("Amostra ativa com {sample_size} dado(s) de mercado utilizado(s)."),
        group: "table3".to_string(),
        item_id: Some("2".to_string()),
        candidate_grade: data_grade.clone(),
    });

    // Check 3: table3-market-data-identification
    checks.push(FactorNormativeCheck {
        id: "table3-market-data-identification".to_string(),
        label: "Identificação dos dados de mercado".to_string(),
        reference: "NBR 14653-2:2011 — Tabela 3, item 3".to_string(),
        reference_id: "NBR2-9.2.2-T3".to_string(),
        status: "manual".to_string(),
        impact: "foundation".to_string(),
        message: "O profissional deve conferir a identificação e as evidências dos dados."
            .to_string(),
        group: "table3".to_string(),
        item_id: Some("3".to_string()),
        candidate_grade: None,
    });

    // Check 4: table3-adjustment-interval
    let factor_set_note = if small_sample_override {
        " A nota de amostra pequena substitui o intervalo de todos os graus."
    } else {
        ""
    };
    checks.push(FactorNormativeCheck {
        id: "table3-adjustment-interval".to_string(),
        label: "Intervalo admissível de ajuste do conjunto de fatores".to_string(),
        reference: "NBR 14653-2:2011 — Tabela 3, item 4".to_string(),
        reference_id: "NBR2-9.2.2-T3".to_string(),
        status: if factor_set.grade.is_some() { "met".to_string() } else { "blocked".to_string() },
        impact: "foundation".to_string(),
        message: if factor_set.grade.is_none() {
            format!("{} elemento(s) com conjunto de fatores fora de todo intervalo admissível.{factor_set_note}", factor_set.outside_element_ids.len())
        } else {
            format!("Conjunto de fatores de {} elemento(s) dentro do intervalo do grau apurado.{factor_set_note}", factor_set.elements.len())
        },
        group: "table3".to_string(),
        item_id: Some("4".to_string()),
        candidate_grade: factor_set.grade.clone(),
    });

    // Check 5: table4-additional-requirements
    checks.push(FactorNormativeCheck {
        id: "table4-additional-requirements".to_string(),
        label: "Exigências adicionais do enquadramento".to_string(),
        reference: "NBR 14653-2:2011 — 9.2.2.1".to_string(),
        reference_id: "NBR2-9.2.2.1".to_string(),
        status: "manual".to_string(),
        impact: "foundation".to_string(),
        message: "O Grau III da Tabela 4 soma 3 exigência(s) sobre o laudo, que dependem de declaração profissional.".to_string(),
        group: "table4".to_string(),
        item_id: None,
        candidate_grade: None,
    });

    // Check 6: precision
    let precision_msg = if !classifiable {
        "A estimativa central não é positiva, e a amplitude relativa não é computável.".to_string()
    } else if precision_state.as_deref() == Some("not_classifiable") {
        format!(
            "Sem classificação de precisão: {}.",
            precision_unclassified_reason.as_deref().unwrap_or("")
        )
    } else {
        format!("Amplitude relativa: {:.2}%.", relative_width.unwrap_or(0.0))
    };
    checks.push(FactorNormativeCheck {
        id: "precision".to_string(),
        label: "Amplitude do intervalo de confiança da média".to_string(),
        reference: "NBR 14653-2:2011 — Tabela 5".to_string(),
        reference_id: "NBR2-9.2.3-T5".to_string(),
        status: if precision_grade.is_some() { "met".to_string() } else { "blocked".to_string() },
        impact: "precision".to_string(),
        message: precision_msg,
        group: "table5".to_string(),
        item_id: None,
        candidate_grade: precision_grade.clone(),
    });

    // Check 7: precision-justification (if not classifiable)
    if precision_state.as_deref() == Some("not_classifiable") {
        checks.push(FactorNormativeCheck {
            id: "precision-justification".to_string(),
            label: "Justificativa da precisão não classificável".to_string(),
            reference: "NBR 14653-2:2011 — Tabela 5, nota".to_string(),
            reference_id: "NBR2-9.2.3-T5-note".to_string(),
            status: "manual".to_string(),
            impact: "precision".to_string(),
            message: "O resultado não recebe grau de precisão: o profissional deve registrar justificativa fundamentada no diagnóstico de mercado antes da conclusão.".to_string(),
            group: "table5".to_string(),
            item_id: None,
            candidate_grade: None,
        });
    }

    // Check 8: admissible-value
    let admissible_msg = if !classifiable {
        "A estimativa central não é positiva, e nenhuma proporção sobre ela é computável."
            .to_string()
    } else if let Some(ref adm) = admissible_value_interval {
        format!(
            "Valor admissível entre {:.2} e {:.2}, pela interseção do campo de arbítrio com o intervalo da média.",
            adm.low, adm.high
        )
    } else {
        "O campo de arbítrio não intercepta o intervalo de confiança da média.".to_string()
    };
    checks.push(FactorNormativeCheck {
        id: "admissible-value".to_string(),
        label: "Valor admissível".to_string(),
        reference: "NBR 14653-2:2011 — Anexo A.10".to_string(),
        reference_id: "NBR2-A.10".to_string(),
        status: if admissible_value_interval.is_some() {
            "met".to_string()
        } else {
            "blocked".to_string()
        },
        impact: "report".to_string(),
        message: admissible_msg,
        group: "annex_a10".to_string(),
        item_id: None,
        candidate_grade: None,
    });

    let is_official =
        req.profile.get("classification").and_then(|v| v.as_str()).unwrap_or("official")
            == "official";

    let missing_items =
        if is_paradigm { vec!["3".to_string()] } else { vec!["1".to_string(), "3".to_string()] };

    let compliance = FactorTreatmentCompliance {
        profile: req.profile.clone(),
        automatic_foundation_ceiling: if is_official { automatic_foundation_ceiling } else { None },
        factor_set,
        precision_grade: if is_official { precision_grade } else { None },
        precision_state: if is_official { precision_state } else { None },
        precision_unclassified_reason: if is_official {
            precision_unclassified_reason
        } else {
            None
        },
        interval_relative_width: relative_width,
        arbitration_interval,
        admissible_value_interval,
        unavailable_reasons,
        foundation_framing: FoundationFraming {
            candidate_grade: None,
            points: None,
            is_final: false,
            missing_professional_items: missing_items,
            pending_additional_requirements: vec![
                "full_report_modality".to_string(),
                "complete_address_and_source_identification".to_string(),
                "adopted_value_equals_central_tendency_point_estimate".to_string(),
            ],
        },
        is_final: false,
        normative_warning: if is_official {
            "candidato — validação profissional pendente".to_string()
        } else {
            "não normativo — validação profissional pendente".to_string()
        },
        checks,
    };

    Ok(FactorTreatmentResult {
        input_hash,
        elements,
        characterization,
        sanitation,
        diagnostics,
        active_element_ids,
        central_estimate: mean,
        standard_deviation,
        mean_confidence_interval,
        confidence_level,
        compliance,
    })
}
