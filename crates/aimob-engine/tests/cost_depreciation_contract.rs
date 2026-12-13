//! Contrato da depreciação e da base de reedição (C2). Os valores esperados vêm da aritmética à
//! mão e do exemplo independente da decisão canônica (#660, critério 1: R=444.000, VR=44.000,
//! d=0,20 → P=80.000 e CB=364.000), nunca do próprio motor. Os casos de recusa seguem os de
//! `aimob-privado@85cf6cf5` (`cost_depreciation_contract.rs`), refeitos sobre a composição do
//! próprio caso em vez de registros de execução.
use aimob_engine::canonical::canonical_hash;
use aimob_engine::financial::cost::Composition;
use aimob_engine::financial::cost::depreciation::{
    CandidateGrade, Depreciation, FramingState, Reedition, Refusal, contract,
};
use aimob_engine::report::{cost_depreciation_document as document, validate_docx_invariants};
use serde_json::{Value, json};

fn declared(statement: &str) -> Value {
    json!({"state":"declared","statement":statement})
}

fn not_applicable(statement: &str) -> Value {
    json!({"state":"not_applicable","statement":statement})
}

fn pending(statement: &str) -> Value {
    json!({"state":"pending","statement":statement})
}

fn price(value: &str) -> Value {
    json!({"state":"declared","value":value})
}

fn row(id: &str, service: &str, unit_cost: &str) -> Value {
    json!({"id":id,"serviceKey":service,"code":id,"description":service,"unit":"m2","unitCost":price(unit_cost)})
}

fn budget(id: &str, service: &str, quantity: &str, row_id: &str) -> Value {
    json!({
        "method":"budget","id":id,"designation":format!("Benfeitoria {id}"),"scopeKeys":[service],
        "lines":[{"id":"l1","serviceKey":service,"quantity":quantity,"quantityBasis":declared("Levantamento."),"unit":"m2","sourceId":"fonte","rowId":row_id}],
        "incidence":{"state":"not_applicable","statement":"Preço já com incidências."},
        "coverage":[]
    })
}

fn repair(id: &str, quantity: &str) -> Value {
    let mut value = budget(id, "reboco", quantity, "r-reboco");
    value.as_object_mut().unwrap().remove("method");
    value
}

/// R(edificacao) = 1000 × 444 = 444.000; R(muro) = 100 × 120 = 12.000.
fn composition(rows: Value, components: Value) -> Composition {
    serde_json::from_value(json!({
        "currency":"BRL","baseDate":"2026-10-07",
        "sources":[{
            "id":"fonte","title":"Publicação sintética","issuer":"Emissor sintético",
            "publication":"DEMO 2026-09","competence":"2026-09","dateStatement":"Competência.",
            "region":{"state":"RS"},"chargeRegime":declared("Desonerado."),
            "conditionsOfUse":"Uso restrito a teste.","data":{"kind":"budget","rows":rows},"coverage":[]
        }],
        "components":components
    }))
    .expect("composição tipada")
}

fn case() -> Composition {
    composition(
        json!([
            row("r-alv", "alvenaria", "444"),
            row("r-muro", "muro", "120"),
            row("r-reboco", "reboco", "40")
        ]),
        json!([
            budget("edificacao", "alvenaria", "1000", "r-alv"),
            budget("muro", "muro", "100", "r-muro")
        ]),
    )
}

fn memory() -> Value {
    json!({
        "homogeneity":not_applicable("Componente único."),"cause":declared("Desgaste físico."),
        "inspection":declared("Vistoria em 2026-10-01."),
        "age":{"state":"declared","value":"20","unit":"years","statement":"Habite-se de 2006."},
        "usefulLife":{"state":"declared","value":"60","unit":"years","statement":"Vida útil declarada."},
        "condition":declared("Reparos simples."),"hypotheses":declared("Sem obsolescência funcional."),
        "basis":declared("Memória técnica anexa.")
    })
}

fn coefficient(kind: &str, amount: &str, residual: &str) -> Value {
    json!({"method":"documented_coefficient",
        "residual":{"amount":price(residual),"basis":declared("Parcela preservada medida.")},
        "coefficient":{"kind":kind,"amount":price(amount),"source":declared("Tabela documentada.")}})
}

fn analytical(repairs: &[&str]) -> Value {
    json!({"method":"analytical","recompositionIds":repairs,
        "inclusion":{"state":"excluded","statement":"A reprodução não contém o reparo."},
        "scopeMap":repairs.iter().map(|id| json!({"recompositionId":id,"reproductionScopeKeys":["muro"],"basis":declared("Reboco do muro.")})).collect::<Vec<_>>()})
}

fn item(item: u8, grade: Option<u8>, ids: Value) -> Value {
    let state = if grade.is_some() { "declared" } else { "pending" };
    json!({"item":item,"state":state,"proposedGrade":grade,"componentIds":ids,"statement":"Julgamento sobre o escopo."})
}

fn foundation(grades: [u8; 3], complete: &str) -> Value {
    let ids = json!(["edificacao", "muro"]);
    json!({
        "items":[item(1,Some(grades[0]),ids.clone()),item(2,Some(grades[1]),ids.clone()),item(3,Some(grades[2]),ids)],
        "completeReport":{"state":complete,"statement":"Laudo completo."},
        "nonFramingReview":not_applicable("Sem não enquadramento.")
    })
}

/// Edificação por coeficiente (exemplo da decisão canônica) e muro pela via analítica: reparo de
/// 50 × 40 = 2.000.
fn wire() -> Value {
    json!({
        "treatments":[
            {"id":"t-edificacao","componentIds":["edificacao"],"memory":memory(),"approach":coefficient("loss_rate","0.20","44000")},
            {"id":"t-muro","componentIds":["muro"],"memory":memory(),"approach":analytical(&["reparo-muro"])}
        ],
        "recompositions":[repair("reparo-muro","50")],
        "foundation":foundation([3,2,2],"declared")
    })
}

fn parse(value: Value) -> Result<Depreciation, serde_json::Error> {
    serde_json::from_value(value)
}

fn run_on(composition: &Composition, value: Value) -> Reedition {
    parse(value).expect("depreciação tipada").reedit(composition).expect("reeditada")
}

fn run(value: Value) -> Reedition {
    run_on(&case(), value)
}

fn refused(value: Value) -> bool {
    parse(value).map_or(true, |depreciation| depreciation.reedit(&case()).is_err())
}

fn exact(amount: Option<&aimob_engine::financial::amount::Amount>) -> Option<&str> {
    amount.map(|amount| amount.exact.as_str())
}

#[test]
fn contract_is_versioned_and_sealed() {
    let sealed = contract();
    assert_eq!(sealed.version, "1.0.0");
    assert_eq!(sealed.sha256.len(), 64);
}

#[test]
fn coefficient_applies_the_loss_only_to_reproduction_minus_residual() {
    let result = run(wire());
    let row = serde_json::to_value(&result.treatments[0]).unwrap();
    assert_eq!(row["reproduction"]["exact"], "444000");
    assert_eq!(row["detail"]["method"], "documented_coefficient");
    assert_eq!(row["detail"]["residual"]["exact"], "44000");
    assert_eq!(row["detail"]["depreciableBase"]["exact"], "400000");
    assert_eq!(row["detail"]["lossRate"], "0.2");
    assert_eq!(row["loss"]["exact"], "80000");
    assert_eq!(row["reedition"]["exact"], "364000");
    assert_eq!(row["scopeKeys"], json!(["alvenaria"]));
}

#[test]
fn analytical_loss_comes_from_the_priced_recomposition_budget() {
    let result = run(wire());
    let muro = &result.treatments[1];
    assert_eq!(exact(muro.reproduction.as_ref()), Some("12000"));
    assert_eq!(exact(muro.loss.as_ref()), Some("2000"));
    assert_eq!(exact(muro.reedition.as_ref()), Some("10000"));
    let row = serde_json::to_value(muro).unwrap();
    assert_eq!(row["detail"]["method"], "analytical");
    assert!(row["detail"].get("residual").is_none(), "VR não se aplica à via analítica");
    assert_eq!(row["detail"]["recompositions"][0]["reproduction"]["exact"], "2000");
    assert_eq!(exact(result.total.as_ref()), Some("374000"));
    assert_eq!(result.rounding_adjustment.as_deref(), Some("0.00"));
}

#[test]
fn remaining_coefficient_and_closed_endpoints_follow_the_residual_base() {
    for (kind, amount, loss, cb) in [
        ("remaining_coefficient", "0.8", "80000", "364000"),
        ("loss_rate", "0", "0", "444000"),
        ("loss_rate", "1", "400000", "44000"),
        ("remaining_coefficient", "1", "0", "444000"),
    ] {
        let mut value = wire();
        value["treatments"][0]["approach"] = coefficient(kind, amount, "44000");
        let result = run(value);
        assert_eq!(exact(result.treatments[0].loss.as_ref()), Some(loss), "{kind} {amount}");
        assert_eq!(exact(result.treatments[0].reedition.as_ref()), Some(cb), "{kind} {amount}");
    }
}

#[test]
fn zero_residual_is_declared_and_not_the_default() {
    let mut value = wire();
    value["treatments"][0]["approach"] = coefficient("loss_rate", "0.20", "0");
    let result = run(value);
    assert_eq!(exact(result.treatments[0].loss.as_ref()), Some("88800"));
    let mut value = wire();
    value["treatments"][0]["approach"]["residual"].as_object_mut().unwrap().remove("amount");
    assert!(refused(value), "residual omitido não vira zero");
}

#[test]
fn pending_residual_coefficient_or_memory_never_becomes_zero_or_a_complete_cb() {
    let edits: [(&str, Value, &str); 5] = [
        (
            "/approach/residual/amount",
            json!({"state":"pending","reason":"Aguardando medição."}),
            "treatment:t-edificacao:residual",
        ),
        (
            "/approach/coefficient/amount",
            json!({"state":"pending","reason":"Fonte em revisão."}),
            "treatment:t-edificacao:coefficient",
        ),
        (
            "/approach/coefficient/source",
            pending("Fonte a confirmar."),
            "treatment:t-edificacao:coefficientSource",
        ),
        (
            "/memory/inspection",
            pending("Vistoria a fazer."),
            "treatment:t-edificacao:memory:inspection",
        ),
        (
            "/memory/age",
            json!({"state":"pending","statement":"Idade a confirmar."}),
            "treatment:t-edificacao:memory:age",
        ),
    ];
    for (pointer, replacement, premise) in edits {
        let mut value = wire();
        *value["treatments"][0].pointer_mut(pointer).unwrap() = replacement;
        let result = run(value);
        assert!(result.treatments[0].loss.is_none(), "{pointer}");
        assert!(result.treatments[0].reedition.is_none(), "{pointer}");
        assert!(result.total.is_none(), "{pointer}");
        assert!(result.rounding_adjustment.is_none(), "{pointer}");
        assert!(result.pending_premises.iter().any(|path| path == premise), "{premise}");
        assert!(result.refusals.contains(&Refusal::PendingPremises));
        assert!(result.refusals.contains(&Refusal::ReeditionUnavailable));
        assert_eq!(result.foundation.table7.state, FramingState::Pending);
        assert!(result.foundation.table7.candidate_grade.is_none());
    }
}

/// Orçamento com a medição pendente e a incidência dada.
fn pending_budget(mut budget: Value, incidence: Value) -> Value {
    budget["lines"][0]["quantityBasis"] = pending("Medição a confirmar.");
    budget["incidence"] = incidence;
    budget
}

#[test]
fn a_pending_premise_names_the_role_of_the_budget_it_belongs_to() {
    let open_rate = json!({"state":"declared","rates":[{"role":"bdi","base":"direct",
        "term":{"state":"pending","coverageKey":"bdi","statement":"BDI a confirmar."}}]});
    let open_coverage = json!([{"key":"bdi","treatment":"pending","statement":"BDI a confirmar."}]);
    for (incidence, coverage, field) in [
        (pending("Incidência a confirmar."), json!([]), "incidence"),
        (open_rate, open_coverage, "term:bdi"),
    ] {
        let mut component =
            pending_budget(budget("muro", "muro", "100", "r-muro"), incidence.clone());
        component["coverage"] = coverage.clone();
        let composition = composition(
            json!([
                row("r-alv", "alvenaria", "444"),
                row("r-muro", "muro", "120"),
                row("r-reboco", "reboco", "40")
            ]),
            json!([budget("edificacao", "alvenaria", "1000", "r-alv"), component]),
        );
        let mut value = wire();
        value["recompositions"][0] = pending_budget(repair("reparo-muro", "50"), incidence);
        value["recompositions"][0]["coverage"] = coverage;
        let premises = run_on(&composition, value).pending_premises;
        for item in ["component:muro", "recomposition:reparo-muro"] {
            for field in ["line:l1:quantityBasis", field] {
                let premise = format!("{item}:{field}");
                assert!(premises.contains(&premise), "{premise} em {premises:?}");
            }
        }
        assert!(!premises.iter().any(|path| path.starts_with("component:reparo-muro")));
        let coverage = premises.iter().any(|path| path == "recomposition:reparo-muro:coverage");
        assert_eq!(coverage, field == "term:bdi", "{premises:?}");
    }
}

#[test]
fn a_charge_outside_the_coverage_map_is_refused_naming_the_role_of_its_budget() {
    let mut value = wire();
    value["recompositions"][0]["incidence"] = json!({"state":"declared","rates":[{"role":"bdi",
        "base":"direct","term":{"state":"declared","value":"0.2","coverageKey":"bdi","statement":"BDI."}}]});
    let error = parse(value).unwrap().reedit(&case()).unwrap_err().to_string();
    assert!(error.contains("A parcela bdi da recomposição reparo-muro"), "{error}");
}

#[test]
fn a_pending_reproduction_price_keeps_r_and_cb_unavailable() {
    let composition = composition(
        json!([
            {"id":"r-alv","serviceKey":"alvenaria","code":"x","description":"x","unit":"m2","unitCost":{"state":"pending","reason":"Sem preço."}},
            row("r-muro", "muro", "120"), row("r-reboco", "reboco", "40")
        ]),
        json!([
            budget("edificacao", "alvenaria", "1000", "r-alv"),
            budget("muro", "muro", "100", "r-muro")
        ]),
    );
    let result = run_on(&composition, wire());
    assert!(result.treatments[0].reproduction.is_none());
    assert!(result.treatments[0].reedition.is_none());
    assert!(result.total.is_none());
    assert!(result.refusals.contains(&Refusal::ReproductionRefused));
    assert!(result.pending_premises.iter().any(|path| path == "source:fonte:row:r-alv"));
}

#[test]
fn residual_rate_and_analytical_loss_outside_their_domains_are_refused_without_clipping() {
    for approach in [
        coefficient("loss_rate", "0.20", "444000.01"),
        coefficient("loss_rate", "1.01", "44000"),
        coefficient("remaining_coefficient", "1.5", "44000"),
        coefficient("loss_rate", "-0.1", "44000"),
        coefficient("loss_rate", "0.20", "-1"),
    ] {
        let mut value = wire();
        value["treatments"][0]["approach"] = approach;
        assert!(refused(value));
    }
    let mut excessive = wire();
    excessive["recompositions"] = json!([repair("reparo-muro", "300.01")]);
    assert!(refused(excessive), "reparo de 12.000,40 excede R=12.000");
    let mut equal = wire();
    equal["recompositions"] = json!([repair("reparo-muro", "300")]);
    assert_eq!(exact(run(equal).treatments[1].reedition.as_ref()), Some("0"));
}

#[test]
fn residual_and_coefficient_cannot_be_declared_not_applicable() {
    let mut value = wire();
    value["treatments"][0]["approach"]["residual"]["basis"] = not_applicable("Sem residual.");
    assert!(refused(value));
    let mut value = wire();
    value["treatments"][0]["approach"]["coefficient"]["source"] = not_applicable("Sem fonte.");
    assert!(refused(value));
}

#[test]
fn every_component_is_depreciated_exactly_once() {
    let mut twice = wire();
    twice["treatments"][1]["componentIds"] = json!(["muro", "edificacao"]);
    assert!(refused(twice), "a mesma reprodução não recebe duas depreciações");
    let mut omitted = wire();
    omitted["treatments"].as_array_mut().unwrap().pop();
    omitted["recompositions"] = json!([]);
    assert!(refused(omitted), "componente sem tratamento seria omissão");
    let mut unknown = wire();
    unknown["treatments"][0]["componentIds"] = json!(["edificacao", "anexo"]);
    assert!(refused(unknown));
    let mut repeated = wire();
    repeated["treatments"][1]["id"] = json!("t-edificacao");
    assert!(refused(repeated));
}

#[test]
fn a_recomposition_is_deducted_once_and_never_while_included() {
    let mut included = wire();
    included["treatments"][1]["approach"]["inclusion"]["state"] = json!("included");
    assert!(refused(included), "reparo já incluído na reprodução não é deduzido de novo");
    let mut unused = wire();
    unused["recompositions"].as_array_mut().unwrap().push(repair("reparo-solto", "1"));
    assert!(refused(unused), "recomposição sem papel declarado");
    let mut cub_repair = wire();
    cub_repair["treatments"][1]["approach"] = analytical(&["reparo-muro", "reparo-muro"]);
    assert!(refused(cub_repair), "o mesmo reparo duas vezes");
    let mut pending_inclusion = wire();
    pending_inclusion["treatments"][1]["approach"]["inclusion"]["state"] = json!("pending");
    let result = run(pending_inclusion);
    assert!(result.treatments[1].loss.is_none());
    assert!(result.pending_premises.iter().any(|path| path == "treatment:t-muro:inclusion"));
}

#[test]
fn the_scope_map_covers_every_repair_and_the_whole_damaged_scope() {
    let mut outside = wire();
    outside["treatments"][1]["approach"]["scopeMap"][0]["reproductionScopeKeys"] =
        json!(["alvenaria"]);
    assert!(refused(outside), "reparo fora do escopo do tratamento");
    let mut missing = wire();
    missing["treatments"][1]["approach"]["scopeMap"] = json!([]);
    assert!(refused(missing));
    let mut repeated = wire();
    repeated["treatments"][1]["approach"]["scopeMap"][0]["reproductionScopeKeys"] =
        json!(["muro", "muro"]);
    assert!(refused(repeated));
}

#[test]
fn a_homogeneous_group_sums_its_members_and_declares_its_homogeneity() {
    let mut value = wire();
    value["treatments"] = json!([{
        "id":"grupo","componentIds":["edificacao","muro"],"memory":memory(),
        "approach":coefficient("loss_rate","0.20","56000")
    }]);
    value["recompositions"] = json!([]);
    value["treatments"][0]["memory"]["homogeneity"] = declared("Mesma idade e padrão.");
    let result = run(value.clone());
    // R = 456.000; D = 400.000; P = 80.000; CB = 376.000.
    assert_eq!(exact(result.treatments[0].reproduction.as_ref()), Some("456000"));
    assert_eq!(exact(result.total.as_ref()), Some("376000"));
    value["treatments"][0]["memory"]["homogeneity"] = not_applicable("Sem grupo.");
    assert!(refused(value), "grupo sem homogeneidade examinada");
}

#[test]
fn land_is_not_an_input_of_the_reedition() {
    let mut value = wire();
    value["landValue"] = json!("300000");
    assert!(refused(value));
}

#[test]
fn the_reedition_is_never_adoptable() {
    let result = run(wire());
    assert!(!result.adoption_eligible);
    assert!(result.refusals.contains(&Refusal::ContractNotQualified));
    assert!(result.refusals.contains(&Refusal::SourcesNotQualified));
    assert!(!result.refusals.contains(&Refusal::PendingPremises));
    assert!(!result.refusals.contains(&Refusal::ReproductionRefused));
    assert_eq!(result.scope, "improvements_only");
    assert!(!result.foundation.qualified);
}

#[test]
fn displayed_rounding_is_reconciled_without_changing_the_authoritative_total() {
    let composition = composition(
        json!([row("ra", "a", "0.01"), row("rb", "b", "0.01")]),
        json!([budget("ca", "a", "1", "ra"), budget("cb", "b", "1", "rb")]),
    );
    let treatment = |id: &str, component: &str| json!({"id":id,"componentIds":[component],"memory":memory(),"approach":coefficient("loss_rate","0.5","0")});
    let ids = json!(["ca", "cb"]);
    let value = json!({
        "treatments":[treatment("ta","ca"),treatment("tb","cb")],
        "recompositions":[],
        "foundation":{"items":[item(1,Some(1),ids.clone()),item(2,Some(1),ids.clone()),item(3,Some(1),ids)],
            "completeReport":not_applicable("Laudo simplificado."),"nonFramingReview":not_applicable("—")}
    });
    let result = run_on(&composition, value);
    assert_eq!(result.treatments[0].reedition.as_ref().unwrap().display2, "0.01");
    assert_eq!(exact(result.total.as_ref()), Some("0.01"));
    assert_eq!(result.total.as_ref().unwrap().display2, "0.01");
    assert_eq!(result.rounding_adjustment.as_deref(), Some("-0.01"));
}

#[test]
fn table7_requires_points_and_mandatory_whole_scope_levels() {
    for (grades, complete, expected, points) in [
        ([3, 2, 2], "declared", Some(CandidateGrade::Three), 7),
        ([3, 2, 2], "pending", Some(CandidateGrade::Two), 7),
        ([2, 3, 3], "declared", Some(CandidateGrade::Two), 8),
        ([2, 2, 1], "declared", Some(CandidateGrade::Two), 5),
        ([1, 3, 3], "declared", Some(CandidateGrade::One), 7),
        ([1, 1, 1], "declared", Some(CandidateGrade::One), 3),
    ] {
        let mut value = wire();
        value["foundation"] = foundation(grades, complete);
        let table7 = run(value).foundation.table7;
        assert_eq!(table7.candidate_grade, expected, "{grades:?} {complete}");
        assert_eq!(table7.declared_total_points, Some(points), "{grades:?}");
        assert_eq!(table7.state, FramingState::DeclaredCandidate);
    }
}

#[test]
fn table6_never_averages_partial_levels_nor_fills_pending_not_met_or_not_applicable() {
    let mut partial = wire();
    partial["foundation"]["items"][0]["componentIds"] = json!(["edificacao"]);
    let foundation = run(partial).foundation;
    assert_eq!(foundation.table7.state, FramingState::Pending);
    assert!(foundation.table7.candidate_grade.is_none());
    assert!(foundation.items[0].declared_points.is_none());
    for (state, expected) in [
        ("pending", FramingState::Pending),
        ("not_met", FramingState::NotEnquadradoCandidate),
        ("not_applicable", FramingState::UnsupportedNotApplicable),
    ] {
        let mut value = wire();
        value["foundation"]["items"][2]["state"] = json!(state);
        value["foundation"]["items"][2]["proposedGrade"] = Value::Null;
        let table7 = run(value).foundation.table7;
        assert_eq!(table7.state, expected, "{state}");
        assert!(table7.candidate_grade.is_none());
        assert!(table7.declared_total_points.is_none());
    }
    for edit in [
        json!({"pointer":"/items/2/proposedGrade","value":0}),
        json!({"pointer":"/items/2/proposedGrade","value":4}),
        json!({"pointer":"/items/2/item","value":1}),
        json!({"pointer":"/items/2/componentIds","value":["muro","muro"]}),
        json!({"pointer":"/items/2/componentIds","value":["anexo"]}),
    ] {
        let mut value = wire();
        *value["foundation"].pointer_mut(edit["pointer"].as_str().unwrap()).unwrap() =
            edit["value"].clone();
        assert!(refused(value), "{edit}");
    }
    let mut missing = wire();
    missing["foundation"]["items"].as_array_mut().unwrap().pop();
    assert!(refused(missing));
    let mut grade_without_declaration = wire();
    grade_without_declaration["foundation"]["items"][0]["state"] = json!("not_met");
    assert!(refused(grade_without_declaration), "não atendido não recebe grau");
}

#[test]
fn citations_cover_every_declaration_and_name_who_cites() {
    let mut value = wire();
    value["treatments"][0]["memory"]["cause"]["evidenceIds"] = json!(["ev-causa"]);
    value["foundation"]["items"][0]["evidenceIds"] = json!(["ev-item"]);
    value["recompositions"][0]["lines"][0]["quantityBasis"]["evidenceIds"] = json!(["ev-reparo"]);
    let depreciation = parse(value).unwrap();
    let cited: Vec<_> =
        depreciation.citations().map(|item| (item.by, item.evidence_id.to_string())).collect();
    for expected in [
        ("treatment:t-edificacao", "ev-causa"),
        ("recomposition:reparo-muro", "ev-reparo"),
        ("foundation", "ev-item"),
    ] {
        let expected = (expected.0.to_string(), expected.1.to_string());
        assert!(cited.contains(&expected), "{expected:?} em {cited:?}");
    }
}

/// Montagem da memória de reedição sobre a depreciação declarada.
fn envelope(depreciation: Value) -> Value {
    let composition = case();
    let reedition = run_on(&composition, depreciation.clone());
    let typed = parse(depreciation).unwrap();
    seal(json!({"composition":composition,"depreciation":typed,"reedition":reedition}))
}

fn seal(analysis: Value) -> Value {
    json!({
        "assemblyVersion":"cost-reedition:1.0.0","state":"evidence_draft",
        "appraisalId":"0b6c2a4e-8f6d-4c1e-9a3b-2d5f7e9c1a20","revision":3,
        "documentHash":"a".repeat(64),"engineVersion":"5.0.0",
        "resultHash":canonical_hash(&analysis).unwrap(),"analysis":analysis
    })
}

#[test]
fn the_reedition_memory_presents_every_part_and_never_a_conclusion() {
    let wire = envelope(wire());
    let bytes = document::render(&wire).unwrap();
    validate_docx_invariants(&bytes).unwrap();
    assert_eq!(bytes, document::render(&wire).unwrap(), "mesmos fatos, mesmos bytes");
    let text = String::from_utf8_lossy(&bytes);
    for expected in [
        "Memória de custo de reedição",
        "Rascunho de evidências",
        "Reedição (CB): R$ 364.000,00 (exato: 364.000)",
        "Residual (VR): R$ 44.000,00",
        "Recomposições deduzidas: R$ 2.000,00",
        // 364.000 + (12.000 − 2.000).
        "Custo de reedição total: R$ 374.000,00",
        "Tabela 7: grau candidato declarado; grau candidato III; pontos 7",
        "Grau qualificado indisponível",
        "Depreciação / treatments / 1 / memory / cause / statement: Desgaste físico.",
        "Composição / sources / 1 / issuer: Emissor sintético",
    ] {
        assert!(text.contains(expected), "falta na memória: {expected}");
    }
}

#[test]
fn the_reedition_memory_refuses_forged_math_even_when_resealed() {
    let wire = envelope(wire());
    let mut analysis = wire["analysis"].clone();
    analysis["reedition"]["total"] = json!({"exact":"1","display2":"1.00"});
    assert!(document::render(&seal(analysis)).is_err(), "selo novo não torna a conta verdadeira");
    let mut promoted = wire["analysis"].clone();
    promoted["reedition"]["adoptionEligible"] = json!(true);
    assert!(document::render(&seal(promoted)).is_err());
    let mut tampered = wire;
    tampered["revision"] = json!(0);
    assert!(document::render(&tampered).is_err());
}

#[test]
fn a_pending_residual_is_unavailable_in_the_memory_and_never_zero() {
    let mut declared = wire();
    declared["treatments"][0]["approach"]["residual"]["amount"] =
        json!({"state":"pending","reason":"Medição em curso."});
    let bytes = document::render(&envelope(declared)).unwrap();
    let text = String::from_utf8_lossy(&bytes);
    assert!(text.contains("Residual (VR): indisponível"));
    assert!(text.contains("Custo de reedição total: indisponível"));
    assert!(text.contains("VR, D e taxa não se aplicam e não valem zero"));
}
