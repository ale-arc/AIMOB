//! Data transfer objects and serialization models for linear regression and model search.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct NamedProjection {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subject_property_id: Option<String>,
    pub designation: String,
    pub values: BTreeMap<String, f64>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct RegressionRequest {
    pub rows: Vec<BTreeMap<String, f64>>,
    pub dependent_variable: String,
    #[serde(default = "default_identity")]
    pub dependent_transformation: String,
    pub independent_variables: Vec<String>,
    #[serde(default)]
    pub transformations: BTreeMap<String, String>,
    #[serde(default = "default_confidence")]
    pub confidence_level: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub projection: Option<BTreeMap<String, f64>>,
    #[serde(default)]
    pub projections: Vec<NamedProjection>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub element_ids: Option<Vec<String>>,
    #[serde(default)]
    pub variable_definitions: Vec<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dependent_variable_definition: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub autocorrelation_ordering: Option<serde_json::Value>,
    #[serde(default = "default_retransformation")]
    pub retransformation_method: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub profile: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub profile_document: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub policy: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inference_contract: Option<super::inference_scope::Contract>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub policy_document: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub serial_scope: Option<super::inference_scope::SerialScope>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selection_provenance: Option<super::inference_scope::SelectionProvenance>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub diagnostics_contract: Option<super::diagnostics::Contract>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub numerical_contract: Option<super::least_squares::NumericalContract>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retransformation_contract: Option<super::retransformation::Contract>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retransformation_assumptions: Option<super::retransformation::Assumptions>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lognormal_interval_contract: Option<super::lognormal_interval::Contract>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub review_contract: Option<super::review_requirements::Contract>,
    /// Ausente nas entradas seladas sob o contrato de suporte 1.0.0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub support_contract: Option<super::support::Contract>,
    /// Ausente nas entradas seladas antes de as sugestões publicarem o operador.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sanitation_contract: Option<super::sanitation::Contract>,
}

fn default_identity() -> String {
    "identity".to_string()
}

fn default_confidence() -> f64 {
    0.80
}

fn default_retransformation() -> String {
    "inverse_function".to_string()
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct RegressionResult {
    pub engine_version: String,
    pub policy: serde_json::Value,
    pub input_hash: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub confidence_level: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub confidence_percent: Option<f64>,
    pub observation_count: usize,
    pub degrees_of_freedom: f64,
    pub coefficients: BTreeMap<String, f64>,
    pub standard_errors: BTreeMap<String, Option<f64>>,
    pub p_values: BTreeMap<String, Option<f64>>,
    pub r_squared: f64,
    pub multiple_correlation_coefficient: f64,
    pub adjusted_r_squared: f64,
    pub f_statistic: Option<f64>,
    pub model_p_value: Option<f64>,
    pub fitted_values: Vec<f64>,
    pub residuals: Vec<f64>,
    pub diagnostics: BTreeMap<String, serde_json::Value>,
    pub dependent_transformation: String,
    pub retransformation_method: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub retransformation_details: Option<serde_json::Value>,
    pub transformed_fitted_values: Vec<f64>,
    pub transformed_residuals: Vec<f64>,
    pub transformations: BTreeMap<String, String>,
    pub descriptive_statistics: BTreeMap<String, serde_json::Value>,
    #[serde(default)]
    pub frequency_distributions: BTreeMap<String, serde_json::Value>,
    pub correlation_matrix: BTreeMap<String, BTreeMap<String, Option<f64>>>,
    #[serde(default)]
    pub partial_correlation_matrix: BTreeMap<String, BTreeMap<String, Option<f64>>>,
    /// Normalidade por faixas, correlações e ajuste na escala de Y (#725). Descritivo:
    /// não alimenta grau, compliance nem enquadramento.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub complementary_diagnostics: Option<serde_json::Value>,
    pub anova: serde_json::Value,
    pub coefficient_statistics: BTreeMap<String, serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub robust_inference: Option<serde_json::Value>,
    pub observations: Vec<serde_json::Value>,
    pub sanitation_suggestions: serde_json::Value,
    pub diagnostic_plots: serde_json::Value,
    pub fit_statistics: serde_json::Value,
    pub elasticities: BTreeMap<String, Option<f64>>,
    /// Equação na escala de Y e elasticidades por ponto de estimação (#724).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_behavior: Option<serde_json::Value>,
    pub sample_ranges: BTreeMap<String, serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub projection: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub compliance: Option<serde_json::Value>,
    #[serde(default)]
    pub projections: Vec<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inference_scope: Option<super::inference_scope::Evidence>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inference_contract: Option<super::inference_scope::Contract>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub diagnostics_contract: Option<super::diagnostics::Contract>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub policy_document: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub numerical_contract: Option<super::least_squares::NumericalContract>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retransformation_contract: Option<super::retransformation::Contract>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lognormal_interval_contract: Option<super::lognormal_interval::Contract>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dependent_inverse_branch: Option<super::transforms::InverseBranch>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub review_contract: Option<super::review_requirements::Contract>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub review_requirements: Option<super::review_requirements::Requirements>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ModelSearchRequest {
    pub rows: Vec<BTreeMap<String, f64>>,
    pub dependent_variable: String,
    #[serde(default = "default_identity")]
    pub dependent_transformation: String,
    #[serde(default)]
    pub dependent_transformations: Vec<String>,
    pub candidate_variables: Vec<String>,
    #[serde(default = "default_transforms")]
    pub transforms: Vec<String>,
    #[serde(default)]
    pub transforms_by_variable: BTreeMap<String, Vec<String>>,
    #[serde(default = "default_max_vars")]
    pub maximum_variables: usize,
    #[serde(default = "default_budget")]
    pub budget: usize,
    #[serde(default = "default_result_limit")]
    pub result_limit: usize,
    #[serde(default)]
    pub expected_signs: BTreeMap<String, String>,
    /// Criterion that orders and cuts the table: `aicc` (default), `adjusted_r_squared` or
    /// `f_statistic`. The last two only within a single scale of Y.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ranking_criterion: Option<String>,
    /// Subjects projected by each candidate of the table under the table contract.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub projections: Vec<NamedProjection>,
    #[serde(default = "default_confidence")]
    pub confidence_level: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub table_contract: Option<super::search_table::Contract>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub profile: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub profile_document: Option<serde_json::Value>,
}

fn default_transforms() -> Vec<String> {
    vec!["identity".to_string()]
}

fn default_max_vars() -> usize {
    5
}

fn default_budget() -> usize {
    100
}

fn default_result_limit() -> usize {
    10
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub struct VariableCandidate {
    pub key: String,
    pub transform: String,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub struct RankedModel {
    pub rank: usize,
    pub dependent_transform: String,
    pub variables: Vec<VariableCandidate>,
    pub aicc: f64,
    pub aicc_original_scale: Option<f64>,
    pub delta_aicc: f64,
    pub akaike_weight: f64,
    pub evidence_classification: String,
    pub adjusted_r_squared: f64,
    pub f_statistic: f64,
    pub maximum_regressor_p_value: f64,
    pub model_p_value: f64,
    pub global_significance_at_5_percent: bool,
    pub regressors_significant_at_10_percent: bool,
    pub coefficients: BTreeMap<String, f64>,
    pub candidate_hash: String,
    /// Fitted intercept, without an original-scale sign (table contract 1.1.0 only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub intercept: Option<super::search_table::Intercept>,
    /// Original-scale sign of each regressor over the sample (table contract only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub original_scale_signs: Option<BTreeMap<String, super::search_table::SignReading>>,
    /// Projection of each subject by the regression of this model (table contract only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub projections: Option<Vec<serde_json::Value>>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ModelSearchResult {
    pub engine_version: String,
    pub profile: serde_json::Value,
    pub dependent_transform: String,
    pub dependent_transforms: Vec<String>,
    pub ranking_metric: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub search_configuration: Option<SearchConfiguration>,
    #[serde(default)]
    pub unavailable_reasons: BTreeMap<String, String>,
    pub budget: usize,
    pub total_candidates: usize,
    pub evaluated_candidates: usize,
    pub accepted_candidates: usize,
    pub skipped_invalid_domain: usize,
    pub skipped_singular: usize,
    pub rejected_by_sign: usize,
    pub truncated: bool,
    pub candidates: Vec<RankedModel>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub table_contract: Option<super::search_table::Contract>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct SearchScaleBudget {
    pub transform: String,
    pub budget: usize,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct SearchConfiguration {
    pub dependent_variable: String,
    pub candidate_variables: Vec<String>,
    pub transforms_by_variable: BTreeMap<String, Vec<String>>,
    pub maximum_variables: usize,
    pub result_limit: usize,
    pub observation_count: usize,
    pub expected_signs: BTreeMap<String, String>,
    pub scale_budgets: Vec<SearchScaleBudget>,
}
