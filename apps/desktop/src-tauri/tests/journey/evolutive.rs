//! Método evolutivo pelas operações do desktop, para as fixtures de fio dos comandos da C3. O caso
//! é próprio e mínimo: o da jornada principal repetiria o evolutivo em cada amostra do histórico.

use crate::wire::WireFixtures;
use aimob_core::{
    AppraisalHistoryItem, AppraisalRevision,
    cost_evolutive::{AdoptedDecision, Evolutive},
    domain::Document,
};
use aimob_desktop::{commands::ops, state::DesktopState};
use aimob_engine::report::validate_docx_invariants;
use serde_json::{Value, json};
use std::path::Path;

const BASE_DATE: &str = "2026-11-21";

fn declared(statement: &str) -> Value {
    json!({"state": "declared", "statement": statement})
}

fn price(value: &str) -> Value {
    json!({"state": "declared", "value": value})
}

fn absent() -> Value {
    json!({"state": "pending", "reason": "Pesquisa em curso."})
}

/// Só o que o tipo exige e as benfeitorias já declaradas em `source`.
fn minimal(source: &Document) -> Document {
    let mut document: Document = serde_json::from_value(json!({
        "title": "Casa pelo evolutivo", "purpose": "Valor de mercado",
        "objective": "Avaliação urbana", "baseDate": BASE_DATE,
        "dependent": {"key": "valor", "label": "Valor total", "unit": "R$"},
        "variables": [{"key": "area", "label": "Área", "unit": "m²"}],
        "subjects": [], "sample": [], "independentVariables": [], "factors": null
    }))
    .expect("documento mínimo");
    document.cost_composition = source.cost_composition.clone();
    document.cost_depreciation = source.cost_depreciation.clone();
    document
}

fn land(id: &str, origin: Value) -> Value {
    let compatibility: Vec<Value> =
        ["property_identity", "right", "area", "condition", "purpose", "economic_nature"]
            .iter()
            .map(|dimension| {
                json!({"dimension": dimension, "state": "compatible", "statement": "Conferido."})
            })
            .collect();
    json!({"id": id, "designation": "Terreno do avaliando", "origin": origin,
        "compatibility": compatibility})
}

/// Terreno pelo involutivo, de outra data-base, com a atualização declarada.
fn external(amount: Value) -> Value {
    let mut land = land(
        "externo",
        json!({"kind": "external", "report": {
            "title": "Laudo do terreno", "method": "involutive",
            "comparativeImpossibility": declared("Sem terrenos à venda na região."),
            "author": "Autor sintético", "credential": "CREA 0000", "baseDate": "2026-05-21",
            "area": price("500"), "amount": amount, "foundationGrade": 2,
            "limitations": "Uso restrito a teste."}}),
    );
    land["update"] = json!({"indexOrResearch": "Índice local", "period": "2026-05 a 2026-11",
        "formula": "300000 × 1,03", "limits": "Só o bairro.", "updatedValue": price("309000")});
    land
}

fn adopted() -> Value {
    let seal = "c".repeat(64);
    let id = "0b6c2a4e-8f6d-4c1e-9a3b-2d5f7e9c1a20";
    json!({"appraisalId": id, "appraisalTitle": "Terreno da quadra", "decisionId": id,
        "decisionHash": seal, "executionId": id, "resultHash": seal, "snapshotHash": seal,
        "subjectId": id, "subjectDesignation": "Lote 1", "baseDate": BASE_DATE, "value": "320000",
        "foundationGrade": 2, "professionalName": "Ana Mendes",
        "professionalRegistration": "CREA-DF 12345/D"})
}

fn scenario(id: &str, factor: Value) -> Value {
    let items = [1, 2, 3].map(|item| {
        json!({"item": item, "state": "declared", "proposedGrade": 2, "statement": "Julgado."})
    });
    json!({"id": id, "name": format!("Hipótese {id}"), "justification": "Premissas do mercado.",
        "landId": "externo", "improvements": {"kind": "case"}, "commercialFactor": factor,
        "foundation": {"items": items, "completeReport": declared("Laudo completo."),
            "nonFramingReview": {"state": "not_applicable", "statement": "Enquadrado."}}})
}

fn inferred(amount: Value) -> Value {
    json!({"nature": "inferred", "amount": amount, "statement": "Mercado local.", "study": {
        "market": "Casas do bairro", "data": "Doze vendas", "method": "Razão entre preço e custo",
        "baseDate": BASE_DATE, "result": amount, "limits": "Só o bairro.",
        "author": declared("Responsável técnico.")}})
}

fn evolutive(land: Value, area: Value, scenarios: Value) -> Value {
    json!({
        "target": {"propertyIdentification": declared("Matrícula 1."),
            "evaluatedRight": declared("Propriedade plena."), "area": area,
            "condition": declared("Livre."), "purpose": declared("Valor de mercado.")},
        "lands": [land], "scenarios": scenarios,
        "choice": {"scenarioId": "a", "justification": "Premissas demonstradas.",
            "professionalName": "Ana Mendes", "professionalRegistration": "CREA-DF 12345/D"}
    })
}

fn parse(value: Value) -> Evolutive {
    serde_json::from_value(value).expect("evolutivo tipado")
}

/// As formas do evolutivo que o caso da jornada não mostra: valores pendentes, terreno interno e
/// benfeitorias próprias do cenário, uma por forma de custo já gravada. Só amostras de fio.
fn other_shapes(costs: &[AppraisalRevision]) -> Vec<Evolutive> {
    let mut pending = external(absent());
    pending["origin"]["report"]["area"] = absent();
    pending["update"]["updatedValue"] = absent();
    let mut shapes = vec![
        parse(evolutive(pending, absent(), json!([scenario("a", inferred(absent()))]))),
        parse(evolutive(
            land("externo", json!({"kind": "internal", "decision": adopted()})),
            price("500"),
            json!([scenario("a", inferred(price("1.05")))]),
        )),
    ];
    shapes.extend(costs.iter().map(|revision| {
        let mut own = scenario("a", inferred(price("1.05")));
        own["improvements"] = json!({"kind": "own",
            "composition": revision.document.cost_composition,
            "depreciation": revision.document.cost_depreciation});
        let mut minimal = evolutive(external(price("300000")), price("500"), json!([own]));
        minimal["lands"] = json!([]);
        minimal.as_object_mut().expect("evolutivo").remove("choice");
        parse(minimal)
    }));
    shapes
}

/// `costs[0]` é a revisão da jornada, cujo CB é 186.800; as demais, as formas de custo gravadas.
pub async fn record(wire: &mut WireFixtures, root: &Path, costs: &[AppraisalRevision]) {
    let state = DesktopState::open_in_dir(root.join("evolutivo")).expect("base do evolutivo");
    let mut document = minimal(&costs[0].document);
    // A composição da jornada cita evidência do seu caso; aqui só interessam as declarações.
    let mut improvements = json!([document.cost_composition, document.cost_depreciation]);
    without_evidence(&mut improvements);
    document.cost_composition = serde_json::from_value(improvements[0].take()).expect("composição");
    document.cost_depreciation =
        serde_json::from_value(improvements[1].take()).expect("depreciação");
    let factor = json!({"nature": "justified", "amount": price("0.9"), "statement": "Retração."});
    document.cost_evolutive = Some(parse(evolutive(
        external(price("300000")),
        price("500"),
        json!([scenario("a", inferred(price("1.05"))), scenario("b", factor)]),
    )));
    let created = ops::create_appraisal(&state, document).await.expect("caso do evolutivo");
    let id = created.id.to_string();
    let args = json!({ "appraisalId": id, "revision": 1 });

    wire.command("cost_evolutive", args, "costEvolutive");
    let report = ops::cost_evolutive(&state, &id, 1).await.expect("evolutivo");
    // À mão: (309.000 + 186.800) × 1,05 = 520.590; × 0,9 = 446.220.
    let value = |index: usize| report.analysis.scenarios[index].value.as_ref().unwrap();
    assert_eq!(value(0).exact, "520590");
    assert_eq!(value(1).exact, "446220");
    assert_eq!(report.document_hash, created.document_hash);
    assert_eq!(report.state, "evidence_draft");
    wire.record_probed("costEvolutive", &report);
    // A sonda lê o primeiro item de cada lista: o segundo cenário leva a comparação com o primeiro.
    let mut compared = report.clone();
    compared.analysis.scenarios.remove(0);
    wire.add_variants("costEvolutive", &compared);

    for (command, name) in
        [("export_cost_evolutive_docx", "evolutivo"), ("export_cost_reedition_docx", "reedicao")]
    {
        let destination = root.join(format!("{name}.docx"));
        wire.command(
            command,
            json!({ "appraisalId": id, "revision": 1, "destinationPath": destination }),
            "exportReportResult",
        );
        let bytes = if name == "evolutivo" {
            ops::cost_evolutive_docx(&state, &id, 1).await.expect("laudo do evolutivo")
        } else {
            ops::cost_reedition_docx(&state, &id, 1).await.expect("memória de reedição")
        };
        validate_docx_invariants(&bytes).expect("DOCX válido");
        let exported =
            ops::write_analysis_docx(&state, &destination, bytes.clone()).await.expect("gravado");
        assert!(exported.exported);
        assert_eq!(std::fs::read(&destination).expect("arquivo gravado"), bytes);
    }
    let blank = ops::write_analysis_docx(&state, Path::new(" "), vec![1]).await;
    assert!(blank.is_err(), "destino em branco é recusado");

    wire.command("list_land_decisions", json!({}), "landDecisions");
    let lands = ops::list_land_decisions(&state).await.expect("terrenos");
    assert!(lands.is_empty(), "nenhuma avaliação desta base tem valor adotado");
    wire.record("landDecisions", &lands);
    let sample: Vec<AdoptedDecision> =
        vec![serde_json::from_value(adopted()).expect("decisão de terreno")];
    wire.add_variants("landDecisions", &sample);

    let revision = AppraisalRevision {
        document: Document { cost_composition: None, cost_depreciation: None, ..created.document },
        ..costs[0].clone()
    };
    let declared = revision.document.cost_evolutive.clone().expect("evolutivo declarado");
    for evolutive in std::iter::once(declared).chain(other_shapes(costs)) {
        let mut sample = revision.clone();
        sample.document.cost_evolutive = Some(evolutive);
        wire.add_variants("history", &vec![AppraisalHistoryItem::Verified(Box::new(sample))]);
    }
}

fn without_evidence(value: &mut Value) {
    match value {
        Value::Object(fields) => {
            fields.remove("evidenceIds");
            fields.values_mut().for_each(without_evidence);
        }
        Value::Array(items) => items.iter_mut().for_each(without_evidence),
        _ => {}
    }
}
