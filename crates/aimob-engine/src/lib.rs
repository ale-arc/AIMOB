//! Pure calculation and document composition. No database, HTTP or migration authority.
pub mod assurance;
pub mod canonical;
mod error;
pub mod factors;
pub mod financial;
pub mod linear;
pub mod methods;
pub mod normative;
pub mod report;

pub use error::EngineError;
pub use linear::{ModelSearchRequest, RegressionRequest, RegressionResult};
pub use report::*;
