use crate::canonical::CanonicalizationError;

#[derive(Debug)]
pub enum EngineError {
    UnsupportedMethod(String),
    Json(String),
    Domain(String),
    Canonicalization(CanonicalizationError),
    /// The observer stopped the run; there is no result, not even a partial one.
    Cancelled,
}
impl std::fmt::Display for EngineError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnsupportedMethod(method) => write!(f, "Método não reconhecido: {method}"),
            Self::Json(error) => write!(f, "Erro de validação/JSON: {error}"),
            Self::Domain(error) => write!(f, "Erro de domínio ou cálculo: {error}"),
            Self::Canonicalization(error) => write!(f, "Erro de canonicalização: {error}"),
            Self::Cancelled => write!(f, "Execução cancelada."),
        }
    }
}
impl std::error::Error for EngineError {}
impl From<serde_json::Error> for EngineError {
    fn from(error: serde_json::Error) -> Self {
        Self::Json(error.to_string())
    }
}
