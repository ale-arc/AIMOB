//! Exame por elemento da amostra: tabela, séries gráficas e sugestões de saneamento.
//!
//! Todas as saídas são indexadas pelo `element_id`; a posição 1-based entre os ativos
//! acompanha cada registro apenas para auditoria. O navegador só desenha e formata.

use serde_json::{Value, json};
use std::collections::BTreeMap;

/// Limiar de triagem do resíduo studentizado (prática estatística, sem efeito normativo direto).
pub const STUDENTIZED_THRESHOLD: f64 = 2.0;

const NO_RESIDUAL_VARIANCE: &str = "Variância residual nula ou abaixo da resolução numérica: o resíduo studentizado não é calculável.";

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
    pub leverage: &'a [f64],
    pub studentized_internal: &'a [f64],
    pub studentized_external: &'a [f64],
    pub cooks_distance: &'a [f64],
    pub dffits: &'a [f64],
    pub has_residual_variance: bool,
}

impl ElementEvidence<'_> {
    fn count(&self) -> usize {
        self.ids.len()
    }

    fn residual_transformed(&self, i: usize) -> f64 {
        self.observed_transformed[i] - self.fitted_transformed[i]
    }

    fn studentized(&self, i: usize) -> Option<f64> {
        self.has_residual_variance.then_some(clean_8(self.studentized_internal[i]))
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
                json!({
                    "position": i + 1,
                    "element_id": self.ids[i],
                    "observed_original": clean_8(observed),
                    "fitted_original": clean_8(self.fitted_original[i]),
                    "residual_original": clean_8(residual_original),
                    "relative_residual": (observed != 0.0).then(|| clean_8(residual_original / observed)),
                    "transformed_fitted": clean_8(self.fitted_transformed[i]),
                    "transformed_residual": clean_8(self.residual_transformed(i)),
                    "leverage": clean_8(self.leverage[i]),
                    "studentized_internal": self.studentized(i),
                    "studentized_external": self.has_residual_variance.then_some(clean_8(self.studentized_external[i])),
                    "cooks_distance": self.has_residual_variance.then_some(clean_8(self.cooks_distance[i])),
                    "dffits": self.has_residual_variance.then_some(clean_8(self.dffits[i])),
                    "variation": {
                        "initial": clean_8(initial[i]),
                        "initial_percent": percent(initial[i], totals[0]),
                        "residual": clean_8(residual[i]),
                        "residual_percent": percent(residual[i], totals[1]),
                        "explained": clean_8(explained[i]),
                        "explained_percent": percent(explained[i], totals[2]),
                    },
                })
            })
            .collect()
    }

    /// Ocorrências de um diagnóstico que atendem ao critério da política efetiva,
    /// identificadas pelo elemento.
    pub fn occurrences(&self, values: &[f64], flagged: impl Fn(f64) -> bool) -> Vec<Value> {
        if !self.has_residual_variance {
            return Vec::new();
        }
        values
            .iter()
            .enumerate()
            .filter(|(_, value)| flagged(**value))
            .map(|(i, value)| {
                json!({"position": i + 1, "element_id": self.ids[i], "statistic": clean_8(*value)})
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
        // O Q-Q ordena os resíduos studentizados sem perder o vínculo com o elemento.
        let mut by_residual: Vec<_> = (0..n).collect();
        by_residual.sort_by(|a, b| {
            self.studentized_internal[*a].total_cmp(&self.studentized_internal[*b]).then(a.cmp(b))
        });
        let normal_qq: Vec<_> = if self.has_residual_variance {
            by_residual
                .iter()
                .enumerate()
                .map(|(rank, &i)| {
                    let probability = (rank as f64 + 0.5) / n as f64;
                    json!({
                        "position": i + 1,
                        "element_id": self.ids[i],
                        "theoretical_quantile": clean_8(standard_normal_quantile(probability)),
                        "sample_quantile": clean_8(self.studentized_internal[i]),
                    })
                })
                .collect()
        } else {
            Vec::new()
        };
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
            "studentized_band": {"low": -STUDENTIZED_THRESHOLD, "high": STUDENTIZED_THRESHOLD},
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
    pub fn suggestions(&self, sample_hash: &str) -> Value {
        let family = if self.has_residual_variance {
            let suggestions: Vec<_> = (0..self.count())
                .filter(|&i| self.studentized_internal[i].abs() > STUDENTIZED_THRESHOLD)
                .map(|i| {
                    json!({
                        "position": i + 1,
                        "element_id": self.ids[i],
                        "statistic": clean_8(self.studentized_internal[i]),
                        "threshold": STUDENTIZED_THRESHOLD,
                        "automatic_exclusion": false,
                    })
                })
                .collect();
            json!({"status": "examined", "suggestions": suggestions})
        } else {
            let not_examined: Vec<_> = (0..self.count())
                .map(|i| json!({"position": i + 1, "element_id": self.ids[i], "reason": NO_RESIDUAL_VARIANCE}))
                .collect();
            json!({"status": "not_examinable", "reason": NO_RESIDUAL_VARIANCE, "not_examined": not_examined})
        };
        let mut family = family;
        family["criterion"] = json!("studentized_residual");
        family["label"] = json!("Resíduo studentizado");
        family["threshold"] = json!(STUDENTIZED_THRESHOLD);
        json!({"sample_hash": sample_hash, "families": [family]})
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

    fn evidence<'a>(
        ids: &'a [String],
        observed: &'a [f64],
        fitted: &'a [f64],
        studentized: &'a [f64],
        zeros: &'a [f64],
        has_residual_variance: bool,
    ) -> ElementEvidence<'a> {
        ElementEvidence {
            ids,
            observed_original: observed,
            fitted_original: fitted,
            observed_transformed: observed,
            fitted_transformed: fitted,
            leverage: zeros,
            studentized_internal: studentized,
            studentized_external: studentized,
            cooks_distance: zeros,
            dffits: zeros,
            has_residual_variance,
        }
    }

    fn ids() -> Vec<String> {
        ["A", "B", "C", "D"].map(String::from).to_vec()
    }

    #[test]
    fn q_q_mantem_o_elemento_depois_da_ordenacao() {
        let ids = ids();
        let studentized = [1.5, -2.5, 0.1, -0.3];
        let zeros = [0.0; 4];
        let data = [1.0, 2.0, 3.0, 4.0];
        let plots = evidence(&ids, &data, &data, &studentized, &zeros, true).plots();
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
        let zeros = [0.0; 4];
        let data = [1.0, 2.0, 3.0, 4.0];
        let value = evidence(&ids, &data, &data, &zeros, &zeros, false).suggestions("h");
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
        let studentized = [1.5, -2.5, 0.1, 2.01];
        let zeros = [0.0; 4];
        let data = [1.0, 2.0, 3.0, 4.0];
        let value = evidence(&ids, &data, &data, &studentized, &zeros, true).suggestions("h");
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
