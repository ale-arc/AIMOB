//! Papel de cada regressora no suporte (#676), lido só dos metadados declarados.
//!
//! A aplicação não adivinha semântica pelo número ou nome: sem metadado, a regressora fica fora
//! da cobertura e da geometria, com motivo.
use serde_json::{Value, json};

/// Estado declarado de uma regressora qualitativa.
#[derive(Clone, Debug)]
pub struct DeclaredState {
    pub value: f64,
    pub meaning: String,
}

#[derive(Clone, Debug)]
pub enum Semantics {
    /// Escala declarada e sem contradição.
    Declared(Vec<DeclaredState>),
    /// Estados sem significado declarado: contagem válida, significado indisponível.
    ScaleMissing,
    /// Mesmo código com significados distintos.
    Contradictory,
}

#[derive(Clone, Debug)]
pub enum Role {
    /// `binary`: o domínio é {0, 1} por definição (dicotômica ou codificação indicadora).
    Qualitative {
        semantics: Semantics,
        origin: Value,
        binary: bool,
    },
    Metric,
    Excluded {
        reason: String,
    },
}

impl Role {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Qualitative { .. } => "qualitative",
            Self::Metric => "metric",
            Self::Excluded { .. } => "excluded",
        }
    }
}

impl Semantics {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Declared(_) => "declared",
            Self::ScaleMissing => "scale_missing",
            Self::Contradictory => "contradictory_scale",
        }
    }

    /// Significado declarado do estado, se houver.
    pub fn meaning(&self, value: f64) -> Option<&str> {
        match self {
            Self::Declared(states) => {
                states.iter().find(|s| s.value == value).map(|s| s.meaning.as_str())
            }
            _ => None,
        }
    }

    /// `false` quando a escala declarada não contém o valor.
    pub fn admits(&self, value: f64) -> bool {
        match self {
            Self::Declared(states) => states.iter().any(|s| s.value == value),
            _ => true,
        }
    }
}

fn declared_scale(definition: &Value) -> Semantics {
    let Some(codes) = definition["scale"]["codes"].as_array().filter(|c| !c.is_empty()) else {
        return Semantics::ScaleMissing;
    };
    let mut states: Vec<DeclaredState> = Vec::new();
    for code in codes {
        let (Some(value), Some(meaning)) = (code["value"].as_f64(), code["meaning"].as_str())
        else {
            return Semantics::Contradictory;
        };
        match states.iter().find(|s| s.value == value) {
            Some(existing) if existing.meaning.trim() != meaning.trim() => {
                return Semantics::Contradictory;
            }
            Some(_) => {}
            None => states.push(DeclaredState { value, meaning: meaning.to_string() }),
        }
    }
    states.sort_by(|a, b| a.value.total_cmp(&b.value));
    Semantics::Declared(states)
}

/// Papel declarado da regressora `key`.
pub fn role(key: &str, definitions: &[Value]) -> Role {
    let Some(definition) = definitions.iter().find(|d| d["key"].as_str() == Some(key)) else {
        return Role::Excluded {
            reason: "Regressora sem metadados declarados na execução; o suporte não infere seu significado.".into(),
        };
    };
    match definition["derivation"]["kind"].as_str() {
        Some("indicator") => {
            let source = definition["derivation"]["source"].as_str().unwrap_or_default();
            let category = definition["derivation"]["category"].as_str().unwrap_or_default();
            let origin = json!({"kind":"indicator","source":source,"category":category});
            let semantics = if source.is_empty() || category.is_empty() {
                Semantics::Contradictory
            } else {
                Semantics::Declared(vec![
                    DeclaredState {
                        value: 0.0,
                        meaning: format!("{source} diferente de “{category}”"),
                    },
                    DeclaredState {
                        value: 1.0, meaning: format!("{source} igual a “{category}”")
                    },
                ])
            };
            return Role::Qualitative { semantics, origin, binary: true };
        }
        Some("product") => {
            return Role::Excluded {
                reason: "Interação derivada: examinada por faixa e alavancagem; sua geometria decorre dos fatores.".into(),
            };
        }
        _ => {}
    }
    match definition["representation"].as_str() {
        Some("quantitative") => Role::Metric,
        Some(representation @ ("dichotomous" | "allocated_code" | "adjusted_code")) => {
            Role::Qualitative {
                semantics: declared_scale(definition),
                origin: json!({"kind":"declared","representation":representation}),
                binary: representation == "dichotomous",
            }
        }
        Some("proxy") => Role::Excluded {
            reason: "Proxy sem declaração métrica explícita: examinada por faixa e alavancagem, fora da distância contínua.".into(),
        },
        _ => Role::Excluded {
            reason: "Representação sem semântica admitida pelo contrato de suporte.".into(),
        },
    }
}
