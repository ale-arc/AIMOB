//! Memória de cálculo que o laudo completo transcreve (NBR 14653-2:2011, 10.1 k e 9.2.1.1 b).
//!
//! Só a regressão publica esta memória; o laudo de fatores é objeto próprio. O motor entrega os
//! números como saíram da execução congelada, e quem formata para o documento é o núcleo.

use std::collections::BTreeMap;

/// Equação do modelo na escala do valor e na escala de estimação.
#[derive(Clone, Debug, PartialEq)]
pub struct Equation {
    pub dependent_scale: String,
    pub transformed_scale: String,
}

/// Linha da tabela de coeficientes: estimativa, t, significância e intervalo de confiança.
#[derive(Clone, Debug, PartialEq)]
pub struct CoefficientRow {
    pub name: String,
    pub estimate: f64,
    pub t_statistic: Option<f64>,
    pub p_value: Option<f64>,
    pub confidence_interval: Option<(f64, f64)>,
    pub transformation: String,
}

/// Valor pontual ou a razão declarada pelo motor para a sua ausência.
#[derive(Clone, Debug, PartialEq)]
pub enum PointValue {
    Value(f64),
    Unavailable(String),
}

/// Par do gráfico de aderência: preço observado (abscissa) e valor estimado (ordenada).
#[derive(Clone, Debug, PartialEq)]
pub struct ObservedEstimated {
    pub element_id: Option<String>,
    pub observed: f64,
    pub estimated: f64,
}

/// Memória do modelo para um avaliando, lida do resultado congelado sem recalcular nada.
#[derive(Clone, Debug, PartialEq)]
pub struct ModelMemory {
    pub confidence_percent: Option<f64>,
    pub dependent_transformation: String,
    /// `None` quando o resultado é anterior à análise do comportamento do modelo (#724).
    pub equation: Option<Equation>,
    pub coefficients: Vec<CoefficientRow>,
    pub r_squared: f64,
    pub adjusted_r_squared: f64,
    pub f_statistic: Option<f64>,
    pub model_p_value: Option<f64>,
    /// Elasticidade de cada regressora no ponto do avaliando; `None` quando o resultado não traz
    /// o ponto do avaliando (execução anterior à análise do comportamento do modelo).
    pub elasticities: Option<BTreeMap<String, PointValue>>,
    pub observations: Vec<ObservedEstimated>,
}
