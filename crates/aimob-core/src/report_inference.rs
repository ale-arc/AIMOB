//! Blocos da montagem 3 do laudo: memória do estimando e requisitos de revisão da inferência.
//!
//! Tudo é transcrito da execução congelada e do julgamento selado na decisão; nada é
//! recalculado. A montagem 2 não os contém e continua reconstruível sem eles.

use crate::models::ExecutionMethod;
use crate::{
    decisions::VerifiedDecision,
    report_content::{paragraph, table},
};
use serde_json::Value;

fn relevance_label(key: &str) -> &str {
    match key {
        "normative_requirement" => "Obrigação normativa",
        "relevant_signal" => "Sinal pertinente",
        "optional_complement" => "Complemento opcional",
        other => other,
    }
}

fn procedure_label(key: &str) -> &str {
    match key {
        "manual" => "Análise manual documentada",
        "graphical" => "Análise gráfica",
        "statistical" => "Teste executado no motor",
        other => other,
    }
}

fn conclusion_label(key: &str) -> &str {
    match key {
        "accepted" => "Aceito após análise",
        "accepted_with_limitations" => "Aceito com limitações registradas",
        "rejected" => "Rejeitado",
        "not_applicable" => "Não aplicável",
        other => other,
    }
}

fn outcome_label(key: &str) -> &str {
    match key {
        "accepted" => "aceito",
        "pending" => "pendente",
        "rejected" => "rejeitado",
        other => other,
    }
}

/// Estimador de Y na escala original: a memória publicada pela execução, linha a linha.
fn estimand_blocks(details: &Value) -> Vec<Value> {
    let Some(lines) = details["memory"].as_array() else {
        return vec![paragraph(
            "Memória do estimando: não disponível: resultado anterior à publicação do estimador de Y; execute novamente.",
        )];
    };
    let rows = lines
        .iter()
        .map(|line| {
            vec![
                line["label"].as_str().unwrap_or_default().to_string(),
                line["text"].as_str().unwrap_or_default().to_string(),
            ]
        })
        .collect();
    vec![
        paragraph(format!(
            "Memória do estimando (contrato de retransformação {}, SHA-256 {}):",
            details["contract"]["version"].as_str().unwrap_or("?"),
            details["contract"]["sha256"].as_str().unwrap_or("?")
        )),
        table(vec!["Elemento".into(), "Registro".into()], rows),
    ]
}

/// Requisitos congelados na execução e a resposta do ato profissional selado na decisão.
fn review_blocks(framing_review: &Value) -> Vec<Value> {
    let document = &framing_review["document"];
    let Some(requirements) = document["reviewRequirements"].as_object() else {
        return vec![paragraph(
            "Requisitos de revisão da inferência: não se aplicam; julgamento sobre resultado anterior ao regime de revisão ou ausente na decisão.",
        )];
    };
    let reviews = document["diagnosticReviews"].as_array();
    let answer = |key: &str| {
        reviews.and_then(|list| list.iter().find(|review| review["key"].as_str() == Some(key)))
    };
    let rows = requirements
        .get("families")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|family| {
            let key = family["key"].as_str().unwrap_or_default();
            let given = answer(key);
            vec![
                family["label"].as_str().unwrap_or(key).to_string(),
                relevance_label(family["relevance"].as_str().unwrap_or_default()).to_string(),
                if family["required"].as_bool() == Some(true) { "Sim" } else { "Não" }.into(),
                given
                    .and_then(|r| r["procedure"].as_str())
                    .map_or("Não conferido", procedure_label)
                    .to_string(),
                given
                    .and_then(|r| r["conclusion"].as_str())
                    .map_or("Não conferido", conclusion_label)
                    .to_string(),
            ]
        })
        .collect();
    let outcome = &document["reviewOutcome"];
    let mut blocks = vec![
        paragraph(format!(
            "Requisitos de revisão da inferência (urban-inference-review {}, selo {}):",
            requirements["contract"]["version"].as_str().unwrap_or("?"),
            requirements["requirementsHash"].as_str().unwrap_or("?")
        )),
        table(
            vec![
                "Família".into(),
                "Relevância".into(),
                "Revisão obrigatória".into(),
                "Procedimento".into(),
                "Conclusão profissional".into(),
            ],
            rows,
        ),
        paragraph(format!(
            "Desfecho do ato profissional: {}. A revisão não qualifica testes estatísticos nem altera a elegibilidade dos intervalos.",
            outcome_label(outcome["status"].as_str().unwrap_or_default())
        )),
    ];
    for reason in outcome["blockingReasons"].as_array().into_iter().flatten() {
        if let Some(text) = reason.as_str() {
            blocks.push(paragraph(format!("Impedimento registrado: {text}")));
        }
    }
    blocks
}

/// Pendência da retransformação que a execução congelou (ADR 0024), para as limitações do laudo.
pub fn pending_limitations(verified: &VerifiedDecision) -> Vec<String> {
    if verified.frozen.execution.method != ExecutionMethod::Regression {
        return Vec::new();
    }
    let wire = verified.frozen.recognized.clone().into_wire();
    wire["retransformation_details"]["pending"]["reason"]
        .as_str()
        .map(str::to_owned)
        .into_iter()
        .collect()
}

/// Blocos acrescidos à memória de cálculo (10.1 k) na montagem 3; vazio fora da regressão.
pub fn blocks(verified: &VerifiedDecision) -> Vec<Value> {
    if verified.frozen.execution.method != ExecutionMethod::Regression {
        return Vec::new();
    }
    let wire = verified.frozen.recognized.clone().into_wire();
    let mut blocks = estimand_blocks(&wire["retransformation_details"]);
    blocks.extend(review_blocks(&verified.decision.document["framingReview"]));
    blocks
}
