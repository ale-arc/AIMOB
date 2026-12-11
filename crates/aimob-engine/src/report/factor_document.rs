//! Frozen factor evidence memory (F5, #707): a DOCX evidence draft, never a concluded report.
//!
//! The assembly is checked against its own seals before any byte is composed: the calculation
//! must be the recognized IC80 result of the sealed execution, the document must be the frozen
//! head, the F4 acts and receipts must be exactly the ones the scope references, and the plan
//! and conversion must come from the same origin. Nothing here adopts, signs or qualifies.
use super::docx::{create_deterministic_zip, escape_xml};
use crate::{
    EngineError,
    canonical::canonical_hash,
    factors::{documentary_framing, mean_interval::DocumentEvidence, value_conversion},
    methods::{Method, RecognizedResult},
};
use serde_json::{Value, json};

/// Assembly identity of the factor evidence memory; independent of the report assembly.
pub const ASSEMBLY_VERSION: &str = "factor-evidence:1.0.0";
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

/// Envelope checks that need no calculation: closed fields, identities, seals and the state.
fn verify_envelope(wire: &Value) -> Result<(), EngineError> {
    let facts = &wire["documentaryFacts"];
    if !closed(wire, &FIELDS)
        || !closed(facts, &FACTS)
        || wire["assemblyVersion"] != ASSEMBLY_VERSION
        || wire["state"] != STATE
        || !["id", "appraisalId", "subjectId", "sourceExecutionId"]
            .iter()
            .all(|key| identity(&wire[*key]))
        || !["inputHash", "resultHash", "snapshotHash"].iter().all(|key| digest(&wire[*key]))
        || !wire["revision"].as_i64().is_some_and(|revision| revision > 0)
        || !wire["preparedAt"].as_str().is_some_and(|text| !text.is_empty())
        || !wire["sourceDocument"].is_object()
        || facts["responsibility"]["status"] != "pending"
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
    let mut body = String::new();
    heading(&mut body, "Memória de tratamento por fatores");
    paragraph(
        &mut body,
        "Rascunho de evidências. Adoção pontual e intervalar bloqueadas: IC80, fatores, fontes e trajetória sem qualificação efetiva. Este arquivo não constitui laudo profissional concluído.",
    );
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
    heading(&mut body, "Responsabilidades e fechamento pendentes");
    facts(&mut body, "Responsabilidade", &wire["documentaryFacts"]["responsibility"]);
    paragraph(
        &mut body,
        "Revisão, credenciais verificadas e assinaturas não foram comprovadas para esta versão. Uma declaração profissional não habilita a família estatística.",
    );
    paragraph(
        &mut body,
        "Referências: ABNT NBR 14653-2, B.7, A.10 e Tabelas 3, 4 e 5 do perfil consultado. Cálculo implementado não comprova aplicabilidade ou conformidade integral.",
    );
    let xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{body}<w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1134" w:right="1134" w:bottom="1134" w:left="1134"/></w:sectPr></w:body></w:document>"#
    );
    if xml.len() > 40 * 1024 * 1024 {
        return Err(invalid("Memória excede o orçamento documental."));
    }
    let types = r#"<?xml version="1.0" encoding="UTF-8"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/><Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/></Types>"#;
    let root = r#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#;
    let rels = r#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/></Relationships>"#;
    let styles = r#"<?xml version="1.0" encoding="UTF-8"?><w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="Liberation Sans" w:hAnsi="Liberation Sans"/><w:sz w:val="20"/></w:rPr></w:rPrDefault></w:docDefaults><w:style w:type="paragraph" w:styleId="Heading1"><w:name w:val="heading 1"/><w:pPr><w:keepNext/></w:pPr><w:rPr><w:b/><w:sz w:val="26"/></w:rPr></w:style></w:styles>"#;
    Ok(create_deterministic_zip(&[
        ("[Content_Types].xml", types.as_bytes()),
        ("_rels/.rels", root.as_bytes()),
        ("word/document.xml", xml.as_bytes()),
        ("word/styles.xml", styles.as_bytes()),
        ("word/_rels/document.xml.rels", rels.as_bytes()),
    ]))
}

fn heading(body: &mut String, text: &str) {
    body.push_str(&format!(
        "<w:p><w:pPr><w:pStyle w:val=\"Heading1\"/><w:keepNext/></w:pPr><w:r><w:t>{}</w:t></w:r></w:p>",
        escape_xml(text)
    ));
}
fn paragraph(body: &mut String, text: &str) {
    body.push_str(&format!(
        "<w:p><w:r><w:t xml:space=\"preserve\">{}</w:t></w:r></w:p>",
        escape_xml(text)
    ));
}
/// Every frozen fact is transcribed under its path; nothing is summarized away or recomputed.
fn facts(body: &mut String, label: &str, value: &Value) {
    match value {
        Value::Object(map) => {
            for (key, value) in map {
                facts(body, &format!("{label} / {key}"), value)
            }
        }
        Value::Array(rows) => {
            if rows.is_empty() {
                paragraph(body, &format!("{label}: coleção vazia, sem inferir suficiência."));
            }
            for (index, row) in rows.iter().enumerate() {
                facts(body, &format!("{label} / {}", index + 1), row)
            }
        }
        Value::Null => paragraph(body, &format!("{label}: indisponível")),
        Value::String(text) => paragraph(body, &format!("{label}: {text}")),
        Value::Bool(flag) => {
            paragraph(body, &format!("{label}: {}", if *flag { "sim" } else { "não" }))
        }
        Value::Number(number) => paragraph(
            body,
            &format!(
                "{label}: {}",
                number.as_f64().map(decimal).unwrap_or_else(|| number.to_string())
            ),
        ),
    }
}
fn display(value: &Value) -> String {
    value.as_f64().map(decimal).unwrap_or_else(|| "indisponível".into())
}
/// pt-BR decimal with up to eight places, or scientific notation outside the readable range.
fn decimal(value: f64) -> String {
    if value != 0.0 && (value.abs() < 1e-8 || value.abs() >= 1e15) {
        return format!("{value:.12e}").replace('.', ",");
    }
    let text = format!("{value:.8}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    text.replace('.', ",")
}
