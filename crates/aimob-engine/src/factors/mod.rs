//! Factor treatment domain, models, engine, and job dispatcher for AIMOB.

mod contract;
pub mod documentary_framing;
pub mod engine;
pub mod foundation;
pub mod homogenization;
pub mod math;
pub mod mean_interval;
mod mean_interval_numerics;
pub mod models;
pub mod sample_judgments;
pub mod sanitation_preview;
mod sanitation_preview_numerics;
pub mod source_contract;
mod validation;
pub mod value_conversion;

pub use contract::verify_method_envelope;
pub use engine::{FactorEngineError, execute_factor_treatment, validate_request};
pub use math::{interval_margin, mean_and_deviation, normal_ppf, student_t_ppf};
pub use models::{
    ElementHomogenization, FactorContribution, FactorDiagnostic, FactorElement,
    FactorNormativeCheck, FactorSetElementFraming, FactorSetFraming, FactorSource,
    FactorTreatmentCompliance, FactorTreatmentRequest, FactorTreatmentResult, FoundationFraming,
    Interval, OfferFactor, SanitationChoice, SanitationRound, SanitationTrail,
    SourceApplicationField, SubjectCharacterization, SubjectDeclaration, SubjectKind,
    validate_no_o2_parity_claim,
};
