//! Exame por elemento da amostra: tabela, séries gráficas e sugestões de saneamento.
//!
//! Todas as saídas são indexadas pelo `element_id`; a posição 1-based entre os ativos
//! acompanha cada registro apenas para auditoria. O navegador só desenha e formata.

use super::influence::Influence;
use super::policy::{Comparison, Screening};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;

const NO_RESIDUAL_VARIANCE: &str = "Variância residual nula ou abaixo da resolução numérica: o resíduo studentizado não é calculável.";

const PROTOCOL: &str = include_str!("../../../../protocols/urban-linear-sanitation/1.0.0.json");

/// Contrato das sugestões que a entrada declara: com ele, cada família publica o operador.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Contract {
    pub version: String,
    pub sha256: String,
}

pub fn contract() -> Contract {
    let protocol: Value = serde_json::from_str(PROTOCOL).expect("protocolo de saneamento");
    Contract {
        version: "1.0.0".into(),
        sha256: crate::canonical::canonical_hash(&protocol).expect("protocolo canônico"),
    }
}

/// Sem declaração, a entrada é anterior ao contrato e reproduz o bloco com que foi selada.
pub fn validate(reference: Option<&Contract>) -> Result<(), String> {
    if reference.is_some_and(|reference| *reference != contract()) {
        return Err("Contrato das sugestões de saneamento com versão ou hash divergente.".into());
    }
    Ok(())
}

/// O bloco publicado traz o contrato e o operador de cada família, ou nenhum dos dois.
pub fn verify_wire(result: &Value) -> Result<(), String> {
    let block = &result["sanitation_suggestions"];
    let declared = block.get("contract");
    let reference: Option<Contract> = declared
        .map(|value| serde_json::from_value(value.clone()))
        .transpose()
        .map_err(|e| e.to_string())?;
    validate(reference.as_ref())?;
    if declared.is_some() && !block["families"].is_array() {
        return Err("Contrato das sugestões de saneamento sem as famílias de critério.".into());
    }
    for family in block["families"].as_array().into_iter().flatten() {
        let reason = if declared.is_some() {
            let published = Comparison::ALL.iter().any(|comparison| {
                family["operator"] == comparison.operator()
                    && family["absolute"] == comparison.absolute()
            });
            (!published).then_some("operador ausente ou fora do contrato")
        } else {
            (family.get("operator").is_some() || family.get("absolute").is_some())
                .then_some("operador publicado sem contrato")
        };
        if let Some(reason) = reason {
            return Err(format!(
                "Sugestões de saneamento, família {}: {reason}.",
                family["criterion"].as_str().unwrap_or("sem critério")
            ));
        }
    }
    Ok(())
}

fn clean_8(v: f64) -> f64 {
    let rounded = (v * 1e8).round() / 1e8;
    if rounded == 0.0 { 0.0 } else { rounded }
}

/// Hash da amostra ativa que alimentou a execução: identidades e valores, na ordem enviada.
///
/// O núcleo calcula o mesmo hash sobre a amostra atual para reconhecer sugestão obsoleta.
pub fn sample_hash(element_ids: &[String], rows: &[BTreeMap<String, f64>]) -> String {
    crate::canonical::canonical_hash(&json!({"element_ids": element_ids, "rows": rows}))
        .expect("amostra com valores finitos")
}

/// Identidades dos elementos; sem identidade enviada, a posição vira rótulo explícito.
pub fn element_ids(ids: Option<&Vec<String>>, count: usize) -> Vec<String> {
    ids.cloned().unwrap_or_else(|| (1..=count).map(|position| format!("#{position}")).collect())
}

/// Ordem dos elementos pelos valores ajustados crescentes, desempate pela posição.
pub fn fitted_order(fitted: &[f64]) -> Vec<usize> {
    let mut order: Vec<_> = (0..fitted.len()).collect();
    order.sort_by(|a, b| fitted[*a].total_cmp(&fitted[*b]).then(a.cmp(b)));
    order
}

/// Grandezas por elemento já calculadas pelo ajuste.
pub struct ElementEvidence<'a> {
    pub ids: &'a [String],
    pub observed_original: &'a [f64],
    pub fitted_original: &'a [f64],
    pub observed_transformed: &'a [f64],
    pub fitted_transformed: &'a [f64],
    pub influence: &'a Influence,
    pub has_residual_variance: bool,
    /// Limiares efetivos: o resíduo discrepante das sugestões e da faixa dos gráficos é o
    /// mesmo do diagnóstico `outliers`.
    pub screening: Screening<'a>,
}

/// Triagem de uma medida por elemento: o que atende ao critério e o que não pôde ser examinado.
pub struct Screened {
    pub statistic: Option<usize>,
    pub status: &'static str,
    pub execution_status: &'static str,
    occurrences: Vec<Value>,
    not_examined: Vec<Value>,
}

impl Screened {
    /// Detalhes do diagnóstico: os do critério, as ocorrências e, se houver, os não examinados.
    pub fn details(self, mut details: Value) -> Value {
        details["occurrences"] = json!(self.occurrences);
        if !self.not_examined.is_empty() {
            details["not_examined"] = json!(self.not_examined);
        }
        details
    }
}

impl ElementEvidence<'_> {
    fn count(&self) -> usize {
        self.ids.len()
    }

    fn residual_transformed(&self, i: usize) -> f64 {
        self.observed_transformed[i] - self.fitted_transformed[i]
    }

    fn studentized(&self, i: usize) -> Option<f64> {
        self.influence.studentized_internal[i].map(clean_8)
    }

    /// Elementos cuja medida ficou indefinida, com o motivo. Sem variância residual o
    /// resultado já declara o motivo para todos e a lista fica vazia.
    fn not_examined(&self, values: &[Option<f64>]) -> Vec<Value> {
        if !self.has_residual_variance {
            return Vec::new();
        }
        (0..self.count())
            .filter(|&i| values[i].is_none())
            .map(|i| {
                json!({"position": i + 1, "element_id": self.ids[i],
                    "reason": self.influence.unavailable_reason[i]})
            })
            .collect()
    }

    /// Triagem pela política efetiva. Elemento não examinado impede concluir `met`.
    pub fn screen(&self, values: &[Option<f64>], flagged: impl Fn(f64) -> bool) -> Screened {
        let occurrences = self.occurrences(values, &flagged);
        let not_examined = self.not_examined(values);
        let status = if !self.has_residual_variance
            || (occurrences.is_empty() && !not_examined.is_empty())
        {
            "manual"
        } else if occurrences.is_empty() {
            "met"
        } else {
            "warning"
        };
        Screened {
            statistic: self.has_residual_variance.then_some(occurrences.len()),
            status,
            execution_status: if self.has_residual_variance { "completed" } else { "skipped" },
            occurrences,
            not_examined,
        }
    }

    /// Linhas da tabela por elemento, com a contribuição às somas de quadrados na escala da regressão.
    pub fn observations(&self) -> Vec<Value> {
        let n = self.count() as f64;
        let mean = self.observed_transformed.iter().sum::<f64>() / n;
        let initial: Vec<f64> =
            self.observed_transformed.iter().map(|y| (y - mean).powi(2)).collect();
        let residual: Vec<f64> =
            (0..self.count()).map(|i| self.residual_transformed(i).powi(2)).collect();
        let explained: Vec<f64> =
            self.fitted_transformed.iter().map(|y| (y - mean).powi(2)).collect();
        let totals = [&initial, &residual, &explained].map(|column| column.iter().sum::<f64>());
        let percent =
            |value: f64, total: f64| (total > 0.0).then(|| clean_8(value / total * 100.0));
        (0..self.count())
            .map(|i| {
                let observed = self.observed_original[i];
                let residual_original = observed - self.fitted_original[i];
                let influence = self.influence;
                let mut row = json!({
                    "position": i + 1,
                    "element_id": self.ids[i],
                    "observed_original": clean_8(observed),
                    "fitted_original": clean_8(self.fitted_original[i]),
                    "residual_original": clean_8(residual_original),
                    "relative_residual": (observed != 0.0).then(|| clean_8(residual_original / observed)),
                    "transformed_fitted": clean_8(self.fitted_transformed[i]),
                    "transformed_residual": clean_8(self.residual_transformed(i)),
                    "leverage": clean_8(influence.leverage[i]),
                    "studentized_internal": self.studentized(i),
                    "studentized_external": influence.studentized_external[i].map(clean_8),
                    "cooks_distance": influence.cooks_distance[i].map(clean_8),
                    "dffits": influence.dffits[i].map(clean_8),
                    "variation": {
                        "initial": clean_8(initial[i]),
                        "initial_percent": percent(initial[i], totals[0]),
                        "residual": clean_8(residual[i]),
                        "residual_percent": percent(residual[i], totals[1]),
                        "explained": clean_8(explained[i]),
                        "explained_percent": percent(explained[i], totals[2]),
                    },
                });
                if let Some(reason) = influence.unavailable_reason[i] {
                    row["influence_unavailable_reason"] = json!(reason);
                }
                row
            })
            .collect()
    }

    /// Ocorrências de um diagnóstico que atendem ao critério da política efetiva,
    /// identificadas pelo elemento.
    fn occurrences(&self, values: &[Option<f64>], flagged: impl Fn(f64) -> bool) -> Vec<Value> {
        if !self.has_residual_variance {
            return Vec::new();
        }
        values
            .iter()
            .enumerate()
            .filter_map(|(i, value)| value.filter(|value| flagged(*value)).map(|value| (i, value)))
            .map(|(i, value)| {
                json!({"position": i + 1, "element_id": self.ids[i], "statistic": clean_8(value)})
            })
            .collect()
    }

    /// Séries prontas para os gráficos; cada ponto carrega o elemento.
    pub fn plots(&self) -> Value {
        let n = self.count();
        let residual_vs_fitted: Vec<_> = (0..n)
            .map(|i| {
                json!({
                    "position": i + 1,
                    "element_id": self.ids[i],
                    "fitted": clean_8(self.fitted_transformed[i]),
                    "residual": clean_8(self.residual_transformed(i)),
                    "studentized_internal": self.studentized(i),
                })
            })
            .collect();
        // O Q-Q ordena os resíduos studentizados definidos sem perder o vínculo com o elemento.
        let mut by_residual: Vec<(usize, f64)> = (0..n)
            .filter_map(|i| self.influence.studentized_internal[i].map(|value| (i, value)))
            .collect();
        by_residual.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
        let available = by_residual.len() as f64;
        let normal_qq: Vec<_> = by_residual
            .iter()
            .enumerate()
            .map(|(rank, &(i, value))| {
                let probability = (rank as f64 + 0.5) / available;
                json!({
                    "position": i + 1,
                    "element_id": self.ids[i],
                    "theoretical_quantile": clean_8(standard_normal_quantile(probability)),
                    "sample_quantile": clean_8(value),
                })
            })
            .collect();
        let adherence: Vec<_> = (0..n)
            .map(|i| {
                json!({
                    "position": i + 1,
                    "element_id": self.ids[i],
                    "observed": clean_8(self.observed_original[i]),
                    "estimated": clean_8(self.fitted_original[i]),
                })
            })
            .collect();
        let ordered_residuals: Vec<_> = fitted_order(self.fitted_transformed)
            .into_iter()
            .enumerate()
            .map(|(rank, i)| {
                json!({
                    "order": rank + 1,
                    "position": i + 1,
                    "element_id": self.ids[i],
                    "fitted": clean_8(self.fitted_transformed[i]),
                    "residual": clean_8(self.residual_transformed(i)),
                })
            })
            .collect();
        json!({
            "residual_vs_fitted": residual_vs_fitted,
            "studentized_band": {"low": -self.screening.outlier_limit(), "high": self.screening.outlier_limit()},
            "normal_qq": normal_qq,
            "normal_qq_unavailable_reason": (!self.has_residual_variance).then_some(NO_RESIDUAL_VARIANCE),
            // ADR 0029: observado na abscissa, estimado na ordenada.
            "adherence": adherence,
            "adherence_axes": {"abscissa": "observed", "ordinate": "estimated"},
            "ordered_residuals": ordered_residuals,
            "ordered_residuals_ordering": "fitted_values_ascending",
        })
    }

    /// Sugestões por família de critério. Sem variância residual, a família declara
    /// cada elemento como valor não examinável, com o motivo; nunca devolve lista vazia.
    /// Examinada a amostra, o elemento de resíduo indefinido sai em `not_examined`.
    ///
    /// Sob o contrato, a família publica o operador ao lado do limiar (#114).
    pub fn suggestions(&self, sample_hash: &str, contract: Option<&Contract>) -> Value {
        let threshold = self.screening.outlier_limit();
        let family = if self.has_residual_variance {
            let studentized = &self.influence.studentized_internal;
            let suggestions: Vec<_> = (0..self.count())
                .filter_map(|i| studentized[i].map(|value| (i, value)))
                .filter(|(_, value)| self.screening.outlier(*value))
                .map(|(i, value)| {
                    json!({
                        "position": i + 1,
                        "element_id": self.ids[i],
                        "statistic": clean_8(value),
                        "threshold": threshold,
                        "automatic_exclusion": false,
                    })
                })
                .collect();
            let mut family = json!({"status": "examined", "suggestions": suggestions});
            let not_examined = self.not_examined(studentized);
            if !not_examined.is_empty() {
                family["not_examined"] = json!(not_examined);
            }
            family
        } else {
            let not_examined: Vec<_> = (0..self.count())
                .map(|i| json!({"position": i + 1, "element_id": self.ids[i], "reason": NO_RESIDUAL_VARIANCE}))
                .collect();
            json!({"status": "not_examinable", "reason": NO_RESIDUAL_VARIANCE, "not_examined": not_examined})
        };
        let mut family = family;
        family["criterion"] = json!("studentized_residual");
        family["label"] = json!("Resíduo studentizado");
        family["threshold"] = json!(threshold);
        let Some(contract) = contract else {
            return json!({"sample_hash": sample_hash, "families": [family]});
        };
        let comparison = self.screening.outlier_comparison();
        family["operator"] = json!(comparison.operator());
        family["absolute"] = json!(comparison.absolute());
        json!({"contract": contract, "sample_hash": sample_hash, "families": [family]})
    }
}

/// Quantil da normal padrão por bisseção sobre a CDF.
fn standard_normal_quantile(probability: f64) -> f64 {
    let mut z = 0.0;
    let mut step = 2.0;
    for _ in 0..30 {
        if super::math::standard_normal_cdf(z) < probability {
            z += step;
        } else {
            z -= step;
        }
        step *= 0.5;
    }
    z
}

#[cfg(test)]
mod tests {
    use super::*;

    fn influence(studentized: &[f64], has_residual_variance: bool) -> Influence {
        let values: Vec<_> =
            studentized.iter().map(|v| has_residual_variance.then_some(*v)).collect();
        let zeros: Vec<_> = values.iter().map(|v| v.map(|_| 0.0)).collect();
        Influence {
            leverage: vec![0.0; studentized.len()],
            studentized_internal: values.clone(),
            studentized_external: values,
            cooks_distance: zeros.clone(),
            dffits: zeros,
            unavailable_reason: vec![None; studentized.len()],
        }
    }

    fn evidence<'a>(
        ids: &'a [String],
        observed: &'a [f64],
        fitted: &'a [f64],
        influence: &'a Influence,
        has_residual_variance: bool,
    ) -> ElementEvidence<'a> {
        ElementEvidence {
            ids,
            observed_original: observed,
            fitted_original: fitted,
            observed_transformed: observed,
            fitted_transformed: fitted,
            influence,
            has_residual_variance,
            screening: Screening(None),
        }
    }

    fn ids() -> Vec<String> {
        ["A", "B", "C", "D"].map(String::from).to_vec()
    }

    #[test]
    fn q_q_mantem_o_elemento_depois_da_ordenacao() {
        let ids = ids();
        let influence = influence(&[1.5, -2.5, 0.1, -0.3], true);
        let data = [1.0, 2.0, 3.0, 4.0];
        let plots = evidence(&ids, &data, &data, &influence, true).plots();
        let order: Vec<_> = plots["normal_qq"]
            .as_array()
            .unwrap()
            .iter()
            .map(|point| point["element_id"].as_str().unwrap().to_string())
            .collect();
        assert_eq!(order, ["B", "D", "C", "A"]);
        assert_eq!(plots["normal_qq"][0]["sample_quantile"], -2.5);
        assert_eq!(plots["normal_qq"][0]["position"], 2);
    }

    #[test]
    fn sugestao_sem_variancia_residual_e_valor_nao_examinavel() {
        let ids = ids();
        let influence = influence(&[0.0; 4], false);
        let data = [1.0, 2.0, 3.0, 4.0];
        let value = evidence(&ids, &data, &data, &influence, false).suggestions("h", None);
        let family = &value["families"][0];
        assert_eq!(family["status"], "not_examinable");
        assert!(family.get("suggestions").is_none());
        assert_eq!(family["not_examined"].as_array().unwrap().len(), 4);
        assert_eq!(family["not_examined"][2]["element_id"], "C");
        assert!(family["reason"].as_str().unwrap().contains("Variância residual"));
    }

    #[test]
    fn sugestao_identifica_o_elemento_e_o_limiar() {
        let ids = ids();
        let influence = influence(&[1.5, -2.5, 0.1, 2.01], true);
        let data = [1.0, 2.0, 3.0, 4.0];
        let value = evidence(&ids, &data, &data, &influence, true).suggestions("h", None);
        let suggestions = value["families"][0]["suggestions"].as_array().unwrap();
        let elements: Vec<_> = suggestions.iter().map(|s| s["element_id"].clone()).collect();
        assert_eq!(elements, [json!("B"), json!("D")]);
        assert_eq!(suggestions[0]["threshold"], 2.0);
        assert_eq!(value["sample_hash"], "h");
    }

    #[test]
    fn hash_da_amostra_muda_com_valor_e_com_identidade() {
        let rows = vec![BTreeMap::from([("y".to_string(), 1.0)])];
        let base = sample_hash(&["A".into()], &rows);
        assert_eq!(base, sample_hash(&["A".into()], &rows));
        assert_ne!(base, sample_hash(&["B".into()], &rows));
        assert_ne!(base, sample_hash(&["A".into()], &[BTreeMap::from([("y".to_string(), 2.0)])]));
    }
}
