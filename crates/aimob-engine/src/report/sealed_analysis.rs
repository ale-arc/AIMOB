//! Envelope dos laudos de análise de uma revisão selada (renda R5, reedição C2 e evolutivo C3):
//! campos fechados, identidades, selo do resultado sobre a análise e estado coerente com a
//! elegibilidade. Conferido antes de qualquer byte, e compartilhado para que os três documentos
//! recusem o mesmo adulterado pelo mesmo motivo.
use super::plain_docx::facts;
use crate::{EngineError, canonical::canonical_hash};
use serde::de::DeserializeOwned;
use serde_json::Value;

/// Estado enquanto a análise tiver recusas: evidência, sem conclusão profissional.
pub const EVIDENCE_DRAFT: &str = "evidence_draft";
/// Estado de uma análise sem recusa alguma.
pub const ADOPTION_RECORD: &str = "adoption_record";
const FIELDS: [&str; 8] = [
    "assemblyVersion",
    "state",
    "appraisalId",
    "revision",
    "documentHash",
    "engineVersion",
    "analysis",
    "resultHash",
];

/// Análise que um laudo transcreve: sua montagem e a elegibilidade que decide o estado.
pub trait Reportable: DeserializeOwned {
    const ASSEMBLY_VERSION: &'static str;

    fn adoption_eligible(&self) -> bool;

    /// Estado que a elegibilidade da análise impõe ao documento.
    fn state(&self) -> &'static str {
        if self.adoption_eligible() { ADOPTION_RECORD } else { EVIDENCE_DRAFT }
    }
}

fn invalid(message: &str) -> EngineError {
    EngineError::Domain(message.into())
}

fn digest(value: &Value) -> bool {
    value.as_str().is_some_and(|s| {
        s.len() == 64 && s.bytes().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
    })
}

fn identity(value: &Value) -> bool {
    value.as_str().is_some_and(|s| {
        s.len() == 36
            && s.bytes().enumerate().all(|(i, c)| {
                if [8, 13, 18, 23].contains(&i) {
                    c == b'-'
                } else {
                    c.is_ascii_digit() || (b'a'..=b'f').contains(&c)
                }
            })
    })
}

/// Confere o envelope e devolve a análise tipada.
pub(super) fn open<T: Reportable>(wire: &Value) -> Result<T, EngineError> {
    let closed = wire.as_object().is_some_and(|object| {
        object.len() == FIELDS.len() && FIELDS.iter().all(|key| object.contains_key(*key))
    });
    let sealed = canonical_hash(&wire["analysis"])
        .is_ok_and(|hash| wire["resultHash"].as_str() == Some(hash.as_str()));
    if !closed
        || wire["assemblyVersion"] != T::ASSEMBLY_VERSION
        || !identity(&wire["appraisalId"])
        || !wire["revision"].as_i64().is_some_and(|revision| revision > 0)
        || !digest(&wire["documentHash"])
        || !digest(&wire["resultHash"])
        || !wire["engineVersion"].as_str().is_some_and(|text| !text.trim().is_empty())
        || !sealed
    {
        return Err(invalid("Montagem do laudo diverge dos campos ou dos selos."));
    }
    let analysis: T = serde_json::from_value(wire["analysis"].clone())
        .map_err(|_| invalid("Análise do laudo fora do contrato."))?;
    if wire["state"] != analysis.state() {
        return Err(invalid("Estado do laudo diverge da elegibilidade da análise."));
    }
    Ok(analysis)
}

/// Identidades e selos que permitem refazer a análise a partir da revisão.
pub(super) fn identities(body: &mut String, wire: &Value) {
    for (label, key) in [
        ("Caso", "appraisalId"),
        ("Revisão selada", "revision"),
        ("Selo do documento", "documentHash"),
        ("Versão do motor", "engineVersion"),
        ("Selo do resultado", "resultHash"),
    ] {
        facts(body, label, &wire[key]);
    }
}

/// Decimal exato do contrato na notação brasileira, sem arredondar.
pub(super) fn pt_br(amount: &str) -> String {
    let (sign, digits) = amount.strip_prefix('-').map_or(("", amount), |rest| ("-", rest));
    let (whole, fraction) = digits.split_once('.').unwrap_or((digits, ""));
    let mut grouped = String::new();
    for (index, ch) in whole.chars().rev().enumerate() {
        if index > 0 && index % 3 == 0 {
            grouped.push('.');
        }
        grouped.push(ch);
    }
    let whole: String = grouped.chars().rev().collect();
    if fraction.is_empty() { format!("{sign}{whole}") } else { format!("{sign}{whole},{fraction}") }
}

pub(super) fn list(items: impl IntoIterator<Item = String>) -> String {
    let items: Vec<String> = items.into_iter().collect();
    if items.is_empty() { "nenhuma".into() } else { items.join("; ") }
}
