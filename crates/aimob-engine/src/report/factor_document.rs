//! Frozen factor evidence memory (F5, #707): a DOCX evidence draft, never a concluded report.
//!
//! The assembly is checked against its own seals before any byte is composed: the calculation
//! must be the recognized IC80 result of the sealed execution, the document must be the frozen
//! head, the F4 acts and receipts must be exactly the ones the scope references, and the plan
//! and conversion must come from the same origin. Nothing here adopts, signs or qualifies: a
//! recorded adoption decision is only transcribed as the responsibility (#61).
use super::plain_docx::{decimal, facts, heading, package, paragraph};
use crate::{
    EngineError,
    canonical::canonical_hash,
    factors::{documentary_framing, mean_interval::DocumentEvidence, value_conversion},
    methods::{Method, RecognizedResult},
};
use serde_json::{Value, json};

/// Assembly identity of the factor evidence memory; independent of the report assembly.
pub const ASSEMBLY_VERSION: &str = ASSEMBLY_1_1;
/// The responsibility may transcribe the sealed adoption decision (#61).
const ASSEMBLY_1_1: &str = "factor-evidence:1.1.0";
/// The responsibility is always pending. Still rendered to re-verify the memories stored with it.
const ASSEMBLY_1_0: &str = "factor-evidence:1.0.0";
/// Responsibility of a memory produced with no adoption decision.
pub const RESPONSIBILITY_PENDING: &str = "pending";
/// Responsibility transcribed from the sealed adoption decision.
pub const RESPONSIBILITY_DECIDED: &str = "decision_recorded";
/// The only state this memory can have: evidence, without professional conclusion.
pub const STATE: &str = "evidence_draft";
const FIELDS: [&str; 16] = [
    "assemblyVersion",
    "state",
    "id",
    "appraisalId",
    "subjectId",
    "sourceExecutionId",
    "revision",
    "inputHash",
    "resultHash",
    "snapshotHash",
    "preparedAt",
    "sourceDocument",
    "calculation",
    "framing",
    "conversion",
    "documentaryFacts",
];
const FACTS: [&str; 3] = ["sampleActs", "sampleReceipts", "responsibility"];
const DECIDED_FIELDS: [&str; 6] = [
    "status",
    "decisionId",
    "decisionHash",
    "professionalName",
    "professionalRegistration",
    "credentialStatus",
];

fn invalid(message: &str) -> EngineError {
    EngineError::Domain(message.into())
}
fn closed(value: &Value, keys: &[&str]) -> bool {
    value.as_object().is_some_and(|object| {
        object.len() == keys.len() && keys.iter().all(|key| object.contains_key(*key))
    })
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
fn hashed(value: &Value) -> Result<String, EngineError> {
    canonical_hash(value).map_err(EngineError::Canonicalization)
}

/// F4 records must be exactly the referenced facts, in order, of the same case and contract.
fn facts_match(records: &Value, refs: &Value, case: &Value) -> Result<bool, EngineError> {
    let (Some(records), Some(refs)) = (records.as_array(), refs.as_array()) else {
        return Ok(false);
    };
    if records.len() != refs.len() {
        return Ok(false);
    }
    let contract = serde_json::to_value(crate::factors::sample_judgments::contract())?;
    for (record, reference) in records.iter().zip(refs) {
        let document = &record["document"];
        if !closed(record, &["id", "hash", "document"])
            || record["id"] != reference["id"]
            || record["hash"] != reference["hash"]
            || document["id"] != record["id"]
            || &document["appraisalId"] != case
            || document["contract"] != contract
            || record["hash"].as_str() != Some(hashed(document)?.as_str())
        {
            return Ok(false);
        }
    }
    Ok(true)
}

fn decided(responsibility: &Value) -> bool {
    responsibility["status"] == RESPONSIBILITY_DECIDED
}

/// The responsibility has a form its assembly version publishes: pending in both, or the
/// transcription of a sealed decision from 1.1.0 on.
fn responsibility_published(version: &Value, responsibility: &Value) -> bool {
    let pending = responsibility["status"] == RESPONSIBILITY_PENDING;
    let filled = |keys: &[&str]| {
        closed(responsibility, keys)
            && keys
                .iter()
                .all(|key| responsibility[*key].as_str().is_some_and(|s| !s.trim().is_empty()))
    };
    match version.as_str() {
        Some(ASSEMBLY_1_0) => pending,
        Some(ASSEMBLY_1_1) if pending => filled(&["status", "reason"]),
        Some(ASSEMBLY_1_1) => {
            decided(responsibility)
                && filled(&DECIDED_FIELDS)
                && identity(&responsibility["decisionId"])
                && digest(&responsibility["decisionHash"])
        }
        _ => false,
    }
}

/// Envelope checks that need no calculation: closed fields, identities, seals and the state.
fn verify_envelope(wire: &Value) -> Result<(), EngineError> {
    let facts = &wire["documentaryFacts"];
    if !closed(wire, &FIELDS)
        || !closed(facts, &FACTS)
        || wire["state"] != STATE
        || !["id", "appraisalId", "subjectId", "sourceExecutionId"]
            .iter()
            .all(|key| identity(&wire[*key]))
        || !["inputHash", "resultHash", "snapshotHash"].iter().all(|key| digest(&wire[*key]))
        || !wire["revision"].as_i64().is_some_and(|revision| revision > 0)
        || !wire["preparedAt"].as_str().is_some_and(|text| !text.is_empty())
        || !wire["sourceDocument"].is_object()
        || !responsibility_published(&wire["assemblyVersion"], &facts["responsibility"])
        || hashed(&wire["calculation"])? != wire["resultHash"].as_str().unwrap_or_default()
    {
        return Err(invalid(
            "Montagem de fatores diverge dos selos ou afirma conclusão profissional.",
        ));
    }
    Ok(())
}

/// The frozen head, subject and F4 facts must be the calculation's own, and the plan and the
/// conversion must be exactly what the engine projects from it for the same origin.
fn verify_evidence(wire: &Value, evidence: &DocumentEvidence<'_>) -> Result<(), EngineError> {
    let facts = &wire["documentaryFacts"];
    let head = &evidence.scope["currentHead"];
    let origin = json!({
        "executionId": wire["sourceExecutionId"], "appraisalId": wire["appraisalId"],
        "revision": wire["revision"], "inputHash": wire["inputHash"],
        "resultHash": wire["resultHash"], "snapshotHash": wire["snapshotHash"],
    });
    let framing = documentary_framing::project(evidence, origin)?;
    let conversion = value_conversion::project(evidence, framing["source"].clone())?;
    if wire["calculation"]["input_hash"] != wire["inputHash"]
        || head["appraisalId"] != wire["appraisalId"]
        || head["revision"] != wire["revision"]
        || head["documentHash"].as_str() != Some(hashed(&wire["sourceDocument"])?.as_str())
        || !wire["sourceDocument"]["subjects"]
            .as_array()
            .is_some_and(|rows| rows.iter().any(|row| row["id"] == wire["subjectId"]))
        || wire["framing"] != framing
        || wire["conversion"] != conversion
        || !facts_match(&facts["sampleActs"], &evidence.scope["actRefs"], &wire["appraisalId"])?
        || !facts_match(
            &facts["sampleReceipts"],
            &evidence.scope["receiptRefs"],
            &wire["appraisalId"],
        )?
    {
        return Err(invalid(
            "Memória diverge da revisão, do avaliando, dos atos ou das projeções congelados.",
        ));
    }
    Ok(())
}

/// Renders the evidence memory as a deterministic DOCX after verifying the assembly.
pub fn render(wire: &Value) -> Result<Vec<u8>, EngineError> {
    verify_envelope(wire)?;
    let recognized = RecognizedResult::decode(Method::Factors, wire["calculation"].clone())?;
    let evidence =
        recognized.factor_document_evidence(wire["subjectId"].as_str().unwrap_or_default())?;
    verify_evidence(wire, &evidence)?;
    let components = evidence.mean_interval;
    let responsibility = &wire["documentaryFacts"]["responsibility"];
    let (notice, closing) = if decided(responsibility) {
        (
            "Rascunho de evidências. A decisão profissional de adoção registrada sobre este cálculo está transcrita na seção de responsabilidade. Este arquivo não constitui laudo profissional concluído.",
            "Responsabilidade registrada e fechamento pendente",
        )
    } else {
        (
            "Rascunho de evidências. Adoção pontual e intervalar bloqueadas: IC80, fatores, fontes e trajetória sem qualificação efetiva. Este arquivo não constitui laudo profissional concluído.",
            "Responsabilidades e fechamento pendentes",
        )
    };
    let mut body = String::new();
    heading(&mut body, "Memória de tratamento por fatores");
    paragraph(&mut body, notice);
    heading(&mut body, "Síntese do cálculo congelado");
    paragraph(
        &mut body,
        &format!(
            "Unidade da referência: {}. Média candidata C: {}. Elementos efetivos: {}. Graus de liberdade: {}.",
            evidence.preparation["priceBasis"]["unit"].as_str().unwrap_or("indisponível"),
            display(&components["center"]["value"]),
            display(&components["count"]),
            display(&components["degreesOfFreedom"]["value"])
        ),
    );
    for (label, key) in [
        ("IC80 candidato original I", "candidateInterval"),
        ("Campo B do perfil", "profileBand"),
        ("Interseção entre I e B, sem cobertura herdada", "intersection"),
    ] {
        let interval = &components[key];
        paragraph(
            &mut body,
            &format!(
                "{label}: [{}; {}]. Motivo de indisponibilidade: {}.",
                display(&interval["lower"]),
                display(&interval["upper"]),
                interval["reason"].as_str().unwrap_or("nenhum")
            ),
        );
    }
    paragraph(
        &mut body,
        &format!(
            "Amplitude relativa original: {}%. Precisão qualificada: pendente. Fundamentação final: pendente.",
            display(&components["originalRelativeWidthPercent"]["value"])
        ),
    );
    heading(&mut body, "Identidade e origem congeladas");
    for (label, key) in [
        ("Memória", "id"),
        ("Caso", "appraisalId"),
        ("Avaliando", "subjectId"),
        ("Execução de cálculo", "sourceExecutionId"),
        ("Selo da entrada", "inputHash"),
        ("Selo do resultado", "resultHash"),
        ("Selo do snapshot", "snapshotHash"),
        ("Data de montagem", "preparedAt"),
    ] {
        facts(&mut body, label, &wire[key]);
    }
    facts(&mut body, "Revisão", &wire["revision"]);
    heading(&mut body, "Objetivo, avaliando e amostra de origem");
    facts(&mut body, "Documento", &wire["sourceDocument"]);
    heading(&mut body, "Referência, base, fontes e homogeneização");
    facts(&mut body, "Preparação", evidence.preparation);
    facts(&mut body, "Homogeneização", evidence.homogenization_evidence);
    heading(&mut body, "Atos e recibos da trajetória auditada");
    facts(&mut body, "Escopo", evidence.scope);
    facts(&mut body, "Ato", &wire["documentaryFacts"]["sampleActs"]);
    facts(&mut body, "Recibo", &wire["documentaryFacts"]["sampleReceipts"]);
    heading(&mut body, "Média, IC80 candidato, campo e interseção");
    paragraph(
        &mut body,
        "I é o IC candidato original da média; B é o campo de arbítrio do perfil. A interseção não herda cobertura e não melhora a precisão. O IC da média não é intervalo de preço de transação individual.",
    );
    facts(&mut body, "Família", evidence.family_ref);
    facts(&mut body, "Contrato", evidence.mean_interval_contract);
    facts(&mut body, "Componentes", evidence.mean_interval);
    heading(&mut body, "Plano documental das Tabelas 3 e 4");
    facts(&mut body, "Plano", &wire["framing"]);
    heading(&mut body, "Magnitudes na referência congelada");
    facts(&mut body, "Conversão", &wire["conversion"]);
    heading(&mut body, "Enquadramento, adoção e limitações");
    facts(&mut body, "Qualificação científica", evidence.scientific_qualification);
    facts(&mut body, "Elegibilidade", evidence.eligibility);
    heading(&mut body, closing);
    facts(&mut body, "Responsabilidade", responsibility);
    paragraph(
        &mut body,
        "Revisão, credenciais verificadas e assinaturas não foram comprovadas para esta versão. Uma declaração profissional não habilita a família estatística.",
    );
    paragraph(
        &mut body,
        "Referências: ABNT NBR 14653-2, B.7, A.10 e Tabelas 3, 4 e 5 do perfil consultado. Cálculo implementado não comprova aplicabilidade ou conformidade integral.",
    );
    package(&body, "Memória excede o orçamento documental.")
}

fn display(value: &Value) -> String {
    value.as_f64().map(decimal).unwrap_or_else(|| "indisponível".into())
}
