//! Suporte multivariado do avaliando ao domínio do modelo (#676).
//!
//! Evidência complementar por avaliando, publicada dentro da projeção da execução congelada:
//! faixas, cobertura qualitativa, alavancagem do ponto novo, vizinhança e envoltório convexo.
//! Cada bloco tem estado e motivo próprios. Nada aqui exclui dados, altera o modelo, o valor
//! adotado, o grau ou o enquadramento normativo de extrapolação.
mod geometry;
mod roles;
mod sealed;
mod simplex;

use super::math::clean_8;
use super::models::RegressionRequest;
use super::regression::Estimation;
use super::transforms::apply_transform;
use geometry::{Membership, Method, Unavailable, WithoutFacets};
use roles::{Role, Semantics};
use serde_json::{Value, json};
use simplex::Containment;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use sealed::Sealed;
pub use sealed::{Contract, contract, validate};

const SCOPE: &str = "Evidência complementar de suporte: orienta exame profissional e nova coleta. Não exclui dados, não altera modelo, valor adotado, grau nem o enquadramento normativo de extrapolação.";
const MARGIN_UNIT: &str = "Distância euclidiana em coordenadas padronizadas pelo estrato (adimensional); não é probabilidade, erro monetário, cobertura de intervalo nem distância física.";

/// Envoltório de um estrato, ou o motivo de indisponibilidade, compartilhado entre avaliandos.
type CachedEnvelope = Rc<Result<geometry::Envelope, Unavailable>>;

/// Regressoras com papel, colunas originais e transformadas já resolvidas.
pub(crate) struct Analyzer<'a> {
    request: &'a RegressionRequest,
    estimation: &'a Estimation,
    sealed: Result<Sealed, String>,
    ids: Vec<String>,
    roles: Vec<(String, Role)>,
    transformed: BTreeMap<String, Vec<f64>>,
    /// Envoltório por estrato (linhas da amostra), calculado uma vez por execução.
    envelopes: RefCell<BTreeMap<Vec<usize>, CachedEnvelope>>,
}

/// Estado de um bloco: calculado, não aplicável ou indisponível, sempre com motivo nos dois últimos.
fn unavailable(code: &str, reason: &str) -> Value {
    json!({"status":"unavailable","reason_code":code,"reason":reason})
}

/// O armazenamento não preserva o sinal de zero: a evidência já sai com o zero canônico.
fn canonical_zero(value: Value) -> Value {
    match value {
        Value::Number(ref n) if n.as_f64() == Some(0.0) && n.is_f64() => json!(0.0),
        Value::Array(items) => Value::Array(items.into_iter().map(canonical_zero).collect()),
        Value::Object(map) => {
            Value::Object(map.into_iter().map(|(k, v)| (k, canonical_zero(v))).collect())
        }
        other => other,
    }
}

fn not_applicable(reason: &str) -> Value {
    json!({"status":"not_applicable","reason_code":"no_admitted_dimension","reason":reason})
}

fn describe(reason: &Unavailable, dimensions: &[String]) -> (String, &'static str) {
    let name = |d: &usize| dimensions.get(*d).cloned().unwrap_or_default();
    match reason {
        Unavailable::TooFewElements { available } => (
            format!("Elementos insuficientes no estrato para padronizar: exige 2, há {available}."),
            "insufficient_points",
        ),
        Unavailable::InsufficientPoints { required, available } => (
            format!("Pontos distintos insuficientes no estrato: exige {required}, há {available}."),
            "insufficient_points",
        ),
        Unavailable::ConstantDimension { dimension } => (
            format!("Dimensão {} constante no estrato: desvio-padrão nulo.", name(dimension)),
            "constant_dimension",
        ),
        Unavailable::NonFinite { dimension } => (
            format!("Padronização não representável na dimensão {}.", name(dimension)),
            "non_finite",
        ),
        Unavailable::AffineRank { rank, required } => (
            format!(
                "Pontos degenerados (colineares/coplanares): posto afim {rank}, exige {required}."
            ),
            "affine_rank",
        ),
        Unavailable::BeyondFacets(WithoutFacets::Dimension { dimensions, limit }) => (
            format!(
                "{dimensions} dimensões numéricas: envoltório fora do contrato inicial (até {limit}). Faixas, alavancagem e vizinhança permanecem."
            ),
            "dimension_out_of_contract",
        ),
        Unavailable::BeyondFacets(WithoutFacets::Points { points, limit }) => (
            format!(
                "{points} pontos distintos excedem o limite operacional de {limit} do contrato."
            ),
            "operational_limit",
        ),
        Unavailable::NumericalLimit => (
            "A programação linear não chegou a uma resposta numericamente certificada.".into(),
            "numerical_limit",
        ),
    }
}

/// Motivo da margem indisponível quando a pertença sai por programação linear.
fn describe_margin(reason: WithoutFacets) -> (String, &'static str) {
    const CONSEQUENCE: &str = "A pertença sai por programação linear, que não mede a distância.";
    match reason {
        WithoutFacets::Dimension { dimensions, limit } => (
            format!(
                "Margem calculada só até {limit} dimensões numéricas, há {dimensions}. {CONSEQUENCE}"
            ),
            "facet_dimension_limit",
        ),
        WithoutFacets::Points { points, limit } => (
            format!(
                "Margem calculada só até {limit} pontos distintos nesta dimensão, há {points}. {CONSEQUENCE}"
            ),
            "facet_point_limit",
        ),
    }
}

/// Leitura do avaliando diante do envoltório, conforme o método que a decidiu.
struct Reading {
    method: &'static str,
    membership: &'static str,
    /// Margem, ou o motivo e o código de ela faltar.
    margin: Result<f64, (String, &'static str)>,
    text: &'static str,
}

impl<'a> Analyzer<'a> {
    pub fn new(request: &'a RegressionRequest, estimation: &'a Estimation) -> Self {
        let ids = super::sanitation::element_ids(request.element_ids.as_ref(), estimation.nobs);
        let roles = request
            .independent_variables
            .iter()
            .map(|key| (key.clone(), roles::role(key, &request.variable_definitions)))
            .collect();
        let transformed = request
            .independent_variables
            .iter()
            .zip(&estimation.exog_cols[1..])
            .map(|(key, column)| (key.clone(), column.clone()))
            .collect();
        Self {
            request,
            estimation,
            sealed: Sealed::load(request.support_contract.as_ref()),
            ids,
            roles,
            transformed,
            envelopes: RefCell::default(),
        }
    }

    fn transformation(&self, key: &str) -> &str {
        self.estimation.transformations.get(key).map_or("identity", String::as_str)
    }

    fn transform_subject(&self, key: &str, value: f64) -> Result<f64, String> {
        apply_transform(&[value], self.transformation(key))?
            .first()
            .copied()
            .filter(|v| v.is_finite())
            .ok_or_else(|| format!("Transformação de {key} não representável no avaliando."))
    }

    fn raw(&self, key: &str) -> &[f64] {
        &self.estimation.raw_columns[key]
    }

    /// Análise completa do avaliando; falha de selo vira indisponibilidade de todos os blocos.
    pub fn analyze(&self, values: &BTreeMap<String, f64>, subject_id: Option<&str>) -> Value {
        let sealed = match &self.sealed {
            Ok(sealed) => sealed,
            Err(reason) => {
                return json!({"status":"unavailable","reason":reason,"scope":SCOPE});
            }
        };
        if self.request.independent_variables.iter().any(|key| !values.contains_key(key)) {
            return json!({"status":"unavailable","reason":"Avaliando sem valor para todas as regressoras.","scope":SCOPE});
        }
        let qualitative: Vec<_> = self
            .roles
            .iter()
            .filter(|(_, role)| matches!(role, Role::Qualitative { .. }))
            .map(|(key, _)| key.clone())
            .collect();
        let stratum: Vec<usize> = (0..self.estimation.nobs)
            .filter(|&row| {
                qualitative.iter().all(|key| Some(&self.raw(key)[row]) == values.get(key))
            })
            .collect();
        let (neighbors, hull, standardization) = self.geometry(values, &stratum, sealed);
        canonical_zero(json!({
            "scope": SCOPE,
            "subject_property_id": subject_id,
            "engine_version": env!("CARGO_PKG_VERSION"),
            "contract": sealed.contract_reference(),
            "policy": sealed.policy_reference(),
            "support_hash": self.identity(values, subject_id, sealed),
            "ranges": self.ranges(values),
            "coverage": self.coverage(values, &qualitative),
            "leverage": self.leverage(values, sealed),
            "stratum": {
                "kind": if qualitative.is_empty() {"active_sample"} else {"exact_qualitative_tuple"},
                "variables": qualitative,
                "states": qualitative.iter().map(|k| (k.clone(), json!(values.get(k)))).collect::<BTreeMap<_,_>>(),
                "element_count": stratum.len(),
                "element_ids": stratum.iter().map(|&row| &self.ids[row]).collect::<Vec<_>>(),
            },
            "standardization": standardization,
            "neighbors": neighbors,
            "hull": hull,
        }))
    }

    /// Identidade do suporte: motor, contrato, política, desenho, amostra e avaliando, sem Y.
    fn identity(
        &self,
        values: &BTreeMap<String, f64>,
        subject_id: Option<&str>,
        sealed: &Sealed,
    ) -> Value {
        let keys = &self.request.independent_variables;
        let pick = |row: &BTreeMap<String, f64>| -> BTreeMap<&String, f64> {
            keys.iter().filter_map(|k| row.get(k).map(|v| (k, *v))).collect()
        };
        let definitions: Vec<_> = self
            .request
            .variable_definitions
            .iter()
            .filter(|d| d["key"].as_str().is_some_and(|k| keys.iter().any(|x| x == k)))
            .collect();
        let identity = json!({
            "engine_version": env!("CARGO_PKG_VERSION"),
            "contract_hash": sealed.contract_hash(),
            "policy_hash": sealed.policy_hash(),
            "independent_variables": keys,
            "transformations": keys.iter().map(|k| (k, self.transformation(k))).collect::<BTreeMap<_,_>>(),
            "variable_definitions": definitions,
            "element_ids": self.ids,
            "rows": self.request.rows.iter().map(pick).collect::<Vec<_>>(),
            "subject_property_id": subject_id,
            "subject": pick(values),
        });
        json!(crate::canonical::canonical_hash(&canonical_zero(identity)).ok())
    }

    fn ranges(&self, values: &BTreeMap<String, f64>) -> Value {
        let variables: Vec<_> = self
            .roles
            .iter()
            .map(|(key, role)| {
                let bounds = |column: &[f64]| {
                    (
                        column.iter().copied().fold(f64::INFINITY, f64::min),
                        column.iter().copied().fold(f64::NEG_INFINITY, f64::max),
                    )
                };
                let (minimum, maximum) = bounds(self.raw(key));
                let (t_minimum, t_maximum) = bounds(&self.transformed[key]);
                let value = values[key];
                let transformed = self.transform_subject(key, value);
                json!({
                    "variable": key,
                    "role": role.code(),
                    "transformation": self.transformation(key),
                    "original": {"minimum":clean_8(minimum),"maximum":clean_8(maximum),"subject":value},
                    "transformed": {"minimum":clean_8(t_minimum),"maximum":clean_8(t_maximum),
                        "subject":transformed.as_ref().ok().map(|v| clean_8(*v))},
                    "inside": value >= minimum && value <= maximum,
                    "unavailable_reason": transformed.err(),
                })
            })
            .collect();
        json!({"status":"computed","population":"active_sample","element_count":self.estimation.nobs,
            "note":"Faixas individuais da amostra ativa congelada; o enquadramento normativo de extrapolação permanece no seu bloco próprio.",
            "variables":variables})
    }

    fn coverage(&self, values: &BTreeMap<String, f64>, qualitative: &[String]) -> Value {
        if qualitative.is_empty() {
            return json!({"status":"not_applicable","reason_code":"no_qualitative_regressor",
                "reason":"O modelo não possui regressora qualitativa declarada: a população é a amostra ativa congelada.",
                "variables":[],"combination":null,"observed_combinations":[]});
        }
        let (mut outside, mut undeclared) = (false, false);
        let variables: Vec<_> = self
            .roles
            .iter()
            .filter_map(|(key, role)| match role {
                Role::Qualitative { semantics, origin, binary } => Some((key, semantics, origin, *binary)),
                _ => None,
            })
            .map(|(key, semantics, origin, binary)| {
                let column = self.raw(key);
                let admits = |v: f64| semantics.admits(v) && (!binary || v == 0.0 || v == 1.0);
                let mut observed: Vec<f64> = column.to_vec();
                observed.sort_by(f64::total_cmp);
                observed.dedup();
                if let Semantics::Declared(states) = semantics {
                    for state in states {
                        if !observed.contains(&state.value) {
                            observed.push(state.value);
                        }
                    }
                    observed.sort_by(f64::total_cmp);
                }
                let states: Vec<_> = observed
                    .iter()
                    .map(|&state| {
                        let rows: Vec<_> = (0..column.len()).filter(|&r| column[r] == state).collect();
                        json!({"value":state,"meaning":semantics.meaning(state),"declared":admits(state),
                            "count":rows.len(),"element_ids":rows.iter().map(|&r| &self.ids[r]).collect::<Vec<_>>()})
                    })
                    .collect();
                let subject = values[key];
                let count = column.iter().filter(|&&v| v == subject).count();
                let status = if !admits(subject) {
                    outside = true;
                    "outside_declared_domain"
                } else if !matches!(semantics, Semantics::Declared(_)) {
                    // A contagem continua publicada; o significado do estado não está declarado.
                    undeclared = true;
                    "semantics_unavailable"
                } else if count > 0 {
                    "observed"
                } else {
                    "not_observed"
                };
                json!({
                    "variable": key, "origin": origin, "semantics_status": semantics.code(),
                    "subject_state": {"value":subject,"meaning":semantics.meaning(subject),"count":count,"status":status},
                    "states": states,
                    "undeclared_sample_values": observed.iter().filter(|v| !admits(**v)).collect::<Vec<_>>(),
                })
            })
            .collect();
        // `+ 0.0` leva −0 a +0: a chave textual não separa estados que `==` considera iguais.
        let tuple = |row: usize| -> Vec<f64> {
            qualitative.iter().map(|k| self.raw(k)[row] + 0.0).collect()
        };
        let mut combinations: BTreeMap<String, (Vec<f64>, Vec<usize>)> = BTreeMap::new();
        for row in 0..self.estimation.nobs {
            let states = tuple(row);
            let key = serde_json::to_string(&states).unwrap_or_default();
            combinations.entry(key).or_insert_with(|| (states, Vec::new())).1.push(row);
        }
        let required: Vec<f64> = qualitative.iter().map(|k| values[k] + 0.0).collect();
        let named = |states: &[f64]| -> BTreeMap<&String, f64> {
            qualitative.iter().zip(states).map(|(k, v)| (k, *v)).collect()
        };
        let matching: Vec<usize> = combinations
            .values()
            .find(|(states, _)| *states == required)
            .map(|(_, rows)| rows.clone())
            .unwrap_or_default();
        let mut observed: Vec<_> = combinations.values().collect();
        observed.sort_by(|a, b| b.1.len().cmp(&a.1.len()).then(a.1[0].cmp(&b.1[0])));
        json!({
            "status": "computed",
            "population": "active_sample",
            "element_count": self.estimation.nobs,
            "variables": variables,
            "combination": {
                "variables": qualitative,
                "required": named(&required),
                "count": matching.len(),
                "element_ids": matching.iter().map(|&r| &self.ids[r]).collect::<Vec<_>>(),
                "status": if outside {"outside_declared_domain"} else if undeclared {"semantics_unavailable"} else if matching.is_empty() {"not_observed"} else {"observed"},
            },
            "observed_combinations": observed.iter().map(|(states, rows)| json!({
                "states": named(states), "count": rows.len(),
                "element_ids": rows.iter().map(|&r| &self.ids[r]).collect::<Vec<_>>(),
            })).collect::<Vec<_>>(),
            "note": "Contagem positiva é combinação observada; zero é não observada. Não há corte de raridade nem produto cartesiano de categorias.",
        })
    }

    fn leverage(&self, values: &BTreeMap<String, f64>, sealed: &Sealed) -> Value {
        let (n, p) = (self.estimation.nobs, self.estimation.p);
        let base = json!({
            "quantity": "new_point_leverage",
            "formula": "h0 = x0' (X'X)^-1 x0, com intercepto e regressoras transformadas",
            "distinct_from": "Não é a diagonal da matriz hat de um elemento do treino: um ponto novo pode ter h0 maior que 1, publicado sem truncamento.",
            "observation_count": n, "parameter_count": p, "rank": p,
            "policy": sealed.policy_reference(),
            "multiplier": sealed.leverage_multiplier(),
            "comparison": sealed.leverage_comparison(),
            "reference_formula": "multiplicador × p / n",
            "label": "referência prática de alavancagem",
        });
        let mut x0 = vec![1.0];
        for key in &self.request.independent_variables {
            match self.transform_subject(key, values[key]) {
                Ok(value) => x0.push(value),
                Err(reason) => {
                    let mut block = base;
                    block["status"] = json!("unavailable");
                    block["reason_code"] = json!("invalid_transformation");
                    block["reason"] = json!(reason);
                    block["value"] = Value::Null;
                    return block;
                }
            }
        }
        let inverse = &self.estimation.xtx_inv;
        let h0: f64 =
            (0..p).map(|i| (0..p).map(|j| x0[i] * inverse[i][j] * x0[j]).sum::<f64>()).sum();
        let mut block = base;
        if !h0.is_finite() {
            block["status"] = json!("unavailable");
            block["reason_code"] = json!("non_finite");
            block["reason"] = json!("Alavancagem não representável numericamente.");
            block["value"] = Value::Null;
            return block;
        }
        let mean = p as f64 / n as f64;
        let reference = sealed.leverage_multiplier() * mean;
        let above = h0 > reference;
        block["status"] = json!("computed");
        block["value"] = json!(clean_8(h0));
        block["exceeds_one"] = json!(h0 > 1.0);
        block["mean_leverage"] = json!(clean_8(mean));
        block["ratio_to_mean"] = json!(clean_8(h0 / mean));
        block["reference"] = json!(clean_8(reference));
        block["above_reference"] = json!(above);
        block["reading"] = json!(if above {
            "Acima da referência prática de alavancagem."
        } else {
            "Não acima da referência prática de alavancagem."
        });
        block
    }

    /// Padronização do estrato, vizinhança e envoltório sobre as dimensões métricas admitidas.
    fn geometry(
        &self,
        values: &BTreeMap<String, f64>,
        stratum: &[usize],
        sealed: &Sealed,
    ) -> (Value, Value, Value) {
        let dimensions: Vec<String> = self
            .roles
            .iter()
            .filter(|(_, role)| matches!(role, Role::Metric))
            .map(|(key, _)| key.clone())
            .collect();
        let omitted: Vec<_> = self
            .roles
            .iter()
            .filter_map(|(key, role)| match role {
                Role::Metric => None,
                Role::Qualitative { .. } => Some(json!({"variable":key,"reason":"Estado discreto: define o estrato e não participa de distância contínua."})),
                Role::Excluded { reason } => Some(json!({"variable":key,"reason":reason})),
            })
            .collect();
        let scope = json!({"dimensions":dimensions,"omitted_dimensions":omitted,
            "population":"stratum","element_count":stratum.len()});
        let with_scope = |mut block: Value| {
            for (key, value) in scope.as_object().into_iter().flatten() {
                block[key] = value.clone();
            }
            block
        };
        if dimensions.is_empty() {
            let reason = "Sem regressora numérica admitida: geometria não aplicável; a cobertura discreta continua disponível.";
            return (
                with_scope(not_applicable(reason)),
                with_scope(not_applicable(reason)),
                with_scope(not_applicable(reason)),
            );
        }
        if stratum.is_empty() {
            let reason = "Estrato vazio: a combinação qualitativa do avaliando não foi observada na amostra.";
            let block = with_scope(unavailable("empty_stratum", reason));
            return (block.clone(), block.clone(), block);
        }
        let columns: Vec<Vec<f64>> = dimensions
            .iter()
            .map(|key| stratum.iter().map(|&row| self.transformed[key][row]).collect())
            .collect();
        let subject: Result<Vec<f64>, String> =
            dimensions.iter().map(|key| self.transform_subject(key, values[key])).collect();
        let subject = match subject {
            Ok(subject) => subject,
            Err(reason) => {
                let block = with_scope(unavailable("invalid_transformation", &reason));
                return (block.clone(), block.clone(), block);
            }
        };
        let tolerance = sealed.tolerance();
        let standardized = geometry::standardize(&columns, tolerance).and_then(|scales| {
            let target = geometry::apply(&subject, &scales)?;
            let points = (0..stratum.len())
                .map(|i| {
                    let point: Vec<f64> = columns.iter().map(|c| c[i]).collect();
                    geometry::apply(&point, &scales)
                })
                .collect::<Result<Vec<_>, _>>()?;
            Ok((scales, target, points))
        });
        let (scales, target, points) = match standardized {
            Ok(parts) => parts,
            Err(reason) => {
                let (text, code) = describe(&reason, &dimensions);
                let block = with_scope(unavailable(code, &text));
                return (block.clone(), block.clone(), block);
            }
        };
        let standardization = with_scope(json!({
            "status":"computed","method":"stratum_mean_and_sample_standard_deviation",
            "parameters": dimensions.iter().zip(&scales).map(|(key, scale)| json!({
                "variable":key,"transformation":self.transformation(key),
                "mean":clean_8(scale.mean),"standard_deviation":clean_8(scale.standard_deviation)})).collect::<Vec<_>>(),
            "subject": dimensions.iter().zip(&target).map(|(k, z)| (k.clone(), clean_8(*z))).collect::<BTreeMap<_,_>>(),
        }));
        (
            with_scope(self.neighbors(&dimensions, stratum, &points, &target, sealed)),
            with_scope(self.hull(&dimensions, stratum, &points, &target, sealed)),
            standardization,
        )
    }

    fn neighbors(
        &self,
        dimensions: &[String],
        stratum: &[usize],
        points: &[Vec<f64>],
        target: &[f64],
        sealed: &Sealed,
    ) -> Value {
        if dimensions.len() > sealed.maximum_neighbor_dimensions() {
            return unavailable(
                "dimension_out_of_contract",
                &format!(
                    "{} dimensões numéricas excedem o limite de {} da vizinhança no contrato inicial.",
                    dimensions.len(),
                    sealed.maximum_neighbor_dimensions()
                ),
            );
        }
        let labelled: Vec<(String, Vec<f64>)> = stratum
            .iter()
            .zip(points)
            .map(|(&row, p)| (self.ids[row].clone(), p.clone()))
            .collect();
        let requested = sealed.neighbor_count();
        let items: Vec<_> = geometry::nearest(target, &labelled, requested)
            .into_iter()
            .map(|(id, distance)| {
                let row = stratum[labelled.iter().position(|(x, _)| x == id).unwrap_or(0)];
                let pick = |source: &dyn Fn(&str) -> f64| -> BTreeMap<String, f64> {
                    self.request
                        .independent_variables
                        .iter()
                        .map(|k| (k.clone(), clean_8(source(k))))
                        .collect()
                };
                json!({
                    "element_id": id,
                    "distance": clean_8(distance),
                    "original": pick(&|k| self.raw(k)[row]),
                    "transformed": pick(&|k| self.transformed[k][row]),
                })
            })
            .collect();
        json!({
            "status":"computed","distance":"euclidean_standardized","requested":requested,
            "available":items.len(),"items":items,"unit":MARGIN_UNIT,
            "note": if items.len() < requested {"Estrato com menos elementos que o número de vizinhos do contrato: todos exibidos, sem caracterizar suficiência."} else {"Vizinhos para exame profissional; não são comparáveis automaticamente aptos à adoção."},
        })
    }

    fn hull(
        &self,
        dimensions: &[String],
        stratum: &[usize],
        points: &[Vec<f64>],
        target: &[f64],
        sealed: &Sealed,
    ) -> Value {
        let limits = sealed.limits(dimensions.len());
        // O envoltório depende só do estrato: avaliandos do mesmo estrato reutilizam o cálculo.
        let cached = self
            .envelopes
            .borrow_mut()
            .entry(stratum.to_vec())
            .or_insert_with(|| Rc::new(geometry::envelope(points, &limits)))
            .clone();
        let located = cached.as_ref().as_ref().map_err(Clone::clone).and_then(|envelope| {
            read_position(envelope, target, limits.tolerance).map(|reading| (envelope, reading))
        });
        let (envelope, reading) = match located {
            Ok(located) => located,
            Err(reason) => {
                let (text, code) = describe(&reason, dimensions);
                return unavailable(code, &text);
            }
        };
        let distinct_points = &envelope.distinct_points;
        let partial = self.roles.iter().any(|(_, role)| !matches!(role, Role::Metric));
        let id_of = |distinct: usize| -> &str {
            let point = &distinct_points[distinct];
            points.iter().position(|p| p == point).map_or("", |i| self.ids[stratum[i]].as_str())
        };
        let plot = match &envelope.method {
            Method::Facets(hull) if dimensions.len() <= 2 => json!({
                "points": stratum.iter().zip(points).map(|(&row, p)| json!({"element_id":self.ids[row],
                    "coordinates":p.iter().map(|v| clean_8(*v)).collect::<Vec<_>>()})).collect::<Vec<_>>(),
                "subject": target.iter().map(|v| clean_8(*v)).collect::<Vec<_>>(),
                "facets": hull.facets.iter().map(|f| f.vertices.iter().map(|&v| id_of(v)).collect::<Vec<_>>()).collect::<Vec<_>>(),
            }),
            _ => Value::Null,
        };
        let mut block = json!({
            "status": "computed",
            "membership": reading.membership,
            // Sem arredondamento: o valor publicado não pode cruzar o zero que decidiu a pertença.
            "margin": reading.margin.as_ref().ok(),
            "margin_unit": MARGIN_UNIT,
            "tolerance": limits.tolerance,
            "distinct_point_count": distinct_points.len(),
            "duplicate_count": points.len() - distinct_points.len(),
            "partial_scope": partial,
            "scope_note": if partial {
                "Envoltório do subconjunto numérico admitido, no estrato do avaliando; não representa todas as colunas do modelo."
            } else {
                "Envoltório de todas as regressoras do modelo, na amostra ativa."
            },
            "reading": reading.text,
            "plot": plot,
        });
        // O bloco do contrato 1.0.0 não declarava o método.
        if limits.linear_programming.is_some() {
            block["method"] = json!(reading.method);
        }
        if let Err((text, code)) = reading.margin {
            block["margin_reason_code"] = json!(code);
            block["margin_reason"] = json!(text);
        }
        block
    }
}

/// Pertença do avaliando pelo método do estrato; a margem só existe com facetas.
fn read_position(
    envelope: &geometry::Envelope,
    target: &[f64],
    tolerance: f64,
) -> Result<Reading, Unavailable> {
    const OUTSIDE: &str = "Fora do envoltório conjunto admitido, ainda que dentro das faixas individuais quando assim indicado.";
    match &envelope.method {
        Method::Facets(hull) => {
            let position = hull.locate(&envelope.distinct_points, target, tolerance);
            Ok(Reading {
                method: "facets",
                membership: position.membership.code(),
                margin: Ok(position.margin),
                text: match position.membership {
                    Membership::Interior => "Dentro do envoltório conjunto admitido.",
                    Membership::Boundary => "Sobre a fronteira do envoltório conjunto admitido.",
                    Membership::Exterior => OUTSIDE,
                },
            })
        }
        Method::LinearProgramming { limits, reason } => {
            let containment =
                simplex::contains(&envelope.distinct_points, target, tolerance, limits)?;
            Ok(Reading {
                method: "linear_programming",
                membership: containment.code(),
                margin: Err(describe_margin(*reason)),
                text: match containment {
                    Containment::Inside => {
                        "Dentro do envoltório conjunto admitido, com a fronteira incluída."
                    }
                    Containment::Outside => OUTSIDE,
                },
            })
        }
    }
}

#[cfg(test)]
mod tests;
