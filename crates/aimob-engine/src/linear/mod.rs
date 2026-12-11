pub mod behavior;
pub mod diagnostics;
pub mod framing;
pub mod inference_scope;
pub mod influence;
pub mod least_squares;
pub mod lognormal_interval;
pub mod math;
pub mod model_search;
pub mod models;
pub mod policy;
pub mod regression;
pub mod retransformation;
pub mod review_requirements;
pub mod robust;
pub mod sanitation;
pub mod search_table;
pub mod transforms;
// Diagnóstico complementar da regressão (#725).
pub(crate) mod complement;
pub(crate) mod descriptive;
// Suporte multivariado do avaliando ao domínio do modelo (#676).
pub(crate) mod support;

pub use models::{ModelSearchRequest, ModelSearchResult, RegressionRequest, RegressionResult};
