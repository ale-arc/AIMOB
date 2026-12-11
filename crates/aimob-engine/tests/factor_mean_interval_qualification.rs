//! Qualification study of the IC80 family (#47): the quantile t(0.90; n-1) of the engine against
//! the independent oracle the study publishes (NIST table, closed forms and the domain
//! boundaries), and the 1.1.0 scope that promotes the family only inside it.
use aimob_engine::{
    canonical::canonical_hash,
    factors::mean_interval,
    methods::{Command, Method, RecognizedResult},
};
use serde_json::{Value, json};

fn decimal(value: &Value) -> f64 {
    value.as_str().expect("decimal text").parse().expect("decimal")
}

fn check(df: &str, reference: f64, tolerance: f64, label: &str) {
    let count = df.parse::<usize>().unwrap() + 1;
    let actual = mean_interval::ic80_quantile(count)
        .unwrap_or_else(|| panic!("{label}: n={count} sem quantil"));
    assert!(
        (actual - reference).abs() <= tolerance,
        "{label} df={df}: {actual:.15} vs {reference:.15} (tolerância {tolerance})"
    );
}

#[test]
fn the_engine_quantile_matches_the_independent_oracle_of_the_study() {
    let study = mean_interval::study();
    let oracle = &study["oracle"];
    let table = &oracle["table"];
    assert!(table["source"].as_str().unwrap().contains("NIST"));
    let tolerance = decimal(&table["tolerance"]) + 1e-12;
    let values = table["values"].as_object().unwrap();
    assert!(values.contains_key("2") && values.contains_key("100"));
    for (df, reference) in values {
        check(df, decimal(reference), tolerance, "tabela NIST");
    }
    for group in ["closedForms", "boundaries"] {
        let tolerance = decimal(&oracle[group]["tolerance"]);
        for (df, reference) in oracle[group]["values"].as_object().unwrap() {
            check(df, decimal(&reference["value"]), tolerance, group);
        }
    }
    let boundaries = &oracle["boundaries"];
    for count in boundaries["unavailableCounts"].as_array().unwrap() {
        let count = count.as_u64().unwrap() as usize;
        assert_eq!(mean_interval::ic80_quantile(count), None, "n={count} fora do domínio");
    }
    for key in ["minimumCount", "maximumCount"] {
        let count = boundaries[key].as_u64().unwrap() as usize;
        assert!(mean_interval::ic80_quantile(count).is_some(), "{key} n={count}");
    }
}

#[test]
fn the_contract_records_the_family_the_version_and_the_study() {
    let current = mean_interval::contract();
    let historical = mean_interval::historical_contract();
    assert_eq!((current.version.as_str(), historical.version.as_str()), ("1.1.0", "1.0.0"));
    assert_eq!(
        historical.sha256,
        "6673790e59589fea74975645906c6687ef6bb02a925d4f713c7fe8c3602a44de"
    );
    let family = mean_interval::family_ref();
    assert_eq!(family.family_version, "1.1.0");
    let schemas: Value = serde_json::from_str(include_str!(
        "../../../protocols/urban-factor-mean-interval/schemas-1.1.0.json"
    ))
    .unwrap();
    assert_eq!(
        schemas["$defs"]["FamilyRef"]["properties"]["familyHash"]["const"], family.family_hash,
        "o schema 1.1.0 fixa o hash da família"
    );
    let study = mean_interval::study_ref();
    assert_eq!(study.study_hash, canonical_hash(&mean_interval::study()).unwrap());
    if let Ok(folder) = std::env::var("AIMOB_F5_CAPTURE_FOLDER") {
        std::fs::create_dir_all(&folder).unwrap();
        let identity = json!({"contract": current, "familyRef": family, "studyRef": study});
        std::fs::write(
            std::path::Path::new(&folder).join("identity-1.1.0.json"),
            serde_json::to_string_pretty(&identity).unwrap(),
        )
        .unwrap();
    }
}

/// A synthetic 1.1.0 request without factors; factors estimated in the case sample are covered
/// by the core integration, over a real source version.
fn request(prices: &[f64], excluded: &[usize], sanitation: Value) -> Value {
    let elements: Vec<_> = prices.iter().enumerate().map(|(i, price)| json!({
        "id": format!("E{i}"), "observedValue": price, "values": {"price": price, "area": 10.0},
        "texts": {"region": "DEMO", "typology": "DEMO"}, "dataNature": "transaction",
        "collectedAt": "2026-10-01", "source": "Exemplo matemático sintético independente",
        "excluded": excluded.contains(&i),
        "justification": if excluded.contains(&i) { "Excluído por ato F4 confirmado individualmente." } else { "" },
        "baseValue": 10,
        "assignment": {"elementId": format!("E{i}"), "offer": {"value": 1, "justification": "Transação sintética sem desconto de anúncio aplicado explicitamente."}, "factors": []}
    })).collect();
    let sample: Vec<_> = elements.iter().map(|e| json!({"id": e["id"], "values": e["values"], "texts": e["texts"], "dataNature": e["dataNature"], "collectedAt": e["collectedAt"], "source": e["source"], "excluded": e["excluded"], "justification": e["justification"]})).collect();
    let mut wire = json!({"sources_contract": {"version": "1.0.0", "sha256": "660bfee68ddad8bbd5ed7191cd0d5a419f4d36660e7dfa7db331e5960ff53bf2"},
      "homogenization_contract": {"version": "1.0.1", "sha256": "530d37b78d5734f12a08e8df8da7abeb46ca13f04bf477f69c33532879f8c9ec"},
      "mean_interval_contract": mean_interval::contract(), "family_ref": mean_interval::family_ref(),
      "attribute_units": {"price": "BRL/m2", "area": "m2"}, "text_keys": ["region", "typology"],
      "preparation": {"subjectId": "12345678-1234-4234-8234-123456789abc", "referenceDate": "2026-10-06",
        "contextKeys": {"regionKey": "region", "typologyKey": "typology"},
        "reference": {"kind": "appraised_property", "id": "12345678-1234-4234-8234-123456789abc", "designation": "Referência matemática DEMO", "values": {"area": 10}, "texts": {"region": "DEMO", "typology": "DEMO"}, "justification": "Referência explicitamente congelada no exemplo matemático sintético."},
        "priceBasis": {"dependentKey": "price", "label": "Preço observado", "unit": "BRL/m2", "category": {"kind": "unit", "baseKey": "area", "currencyUnit": "BRL", "baseUnit": "m2"}, "baseLabel": "Área", "referenceBase": 10, "source": "Base declarada no exemplo matemático sintético, sem qualificação."},
        "canonicalSampleHash": canonical_hash(&json!(sample)).unwrap(), "elements": elements, "sourceVersions": []}});
    let act_refs: Vec<Value> = sanitation["exclusions"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|e| json!({"id": e["actId"], "hash": e["actHash"]}))
        .collect();
    wire["scope"] = json!({"currentHead": {"appraisalId": "12345678-1234-4234-8234-123456789001", "revision": 2, "documentHash": "a".repeat(64), "canonicalSampleHash": wire["preparation"]["canonicalSampleHash"]}, "actRefs": act_refs, "receiptRefs": [], "factorTreatment": "engine_assessed", "sanitation": sanitation});
    wire
}

fn run(wire: Value) -> RecognizedResult {
    Command::decode(Method::Factors, wire).unwrap().execute().unwrap()
}

const SUBJECT: &str = "12345678-1234-4234-8234-123456789abc";

#[test]
fn external_factors_without_exclusions_conclude_with_nominal_coverage_and_central_basis() {
    let recognized = run(request(&[99.0, 108.0, 126.0], &[], json!({"kind": "none"})));
    let basis = recognized.adoption_basis(SUBJECT).unwrap();
    assert!(basis.central_only);
    assert!((basis.point_estimate - 111.0).abs() < 1e-9);
    let interval = basis.confidence_interval.as_ref().unwrap();
    assert!((interval.high - interval.low - 2.0 * 14.966629547095766).abs() < 1e-9);
    let band = basis.arbitration_interval.as_ref().unwrap();
    assert!((band.low - 0.85 * 111.0).abs() < 1e-9 && (band.high - 1.15 * 111.0).abs() < 1e-9);
    let admissible = basis.admissible_value_interval.market_value.as_ref().unwrap();
    assert!(admissible.low >= interval.low.max(band.low) - 1e-12);
    assert!(basis.prediction_interval.is_none() && basis.admissible_value_interval.price.is_none());
    assert!(basis.unavailable_reasons.contains_key("price"));
    assert!(recognized.adoption_basis("other-subject").is_err(), "nenhum IC de outro alvo");
    let wire = recognized.into_wire();
    assert_eq!(wire["engine_version"], "4.1.0");
    assert_eq!(wire["classification"], "qualified_mean_interval");
    let qualification = &wire["scientificQualification"];
    assert_eq!(qualification["status"], "qualified_in_scope");
    assert_eq!(qualification["coverage"], "nominal");
    assert_eq!(qualification["limitations"], json!([]));
    assert_eq!(qualification["studyRef"], json!(mean_interval::study_ref()));
    for key in ["precision", "pointAdoption", "intervalAdoption", "reportConclusion"] {
        assert_eq!(wire["eligibility"][key], true, "{key}");
    }
    let precision = &wire["meanInterval"]["precision"];
    assert_eq!(
        (precision["state"].as_str(), precision["qualifiedGrade"].as_str()),
        (Some("qualified"), Some("III"))
    );
    assert_eq!(precision["qualifiedGrade"], precision["candidateGrade"], "a precisão vem de I");
    assert_eq!(wire["meanInterval"]["intersection"]["inheritsCoverage"], false);
    assert_eq!(RecognizedResult::decode(Method::Factors, wire.clone()).unwrap().into_wire(), wire);
}

#[test]
fn chauvenet_confirmed_exclusions_conclude_with_conditional_coverage_as_limitation() {
    let sanitation = json!({"kind": "chauvenet_confirmed_prefix", "exclusions": [
        {"elementId": "E3", "actId": "12345678-1234-4234-8234-1234567890aa", "actHash": "b".repeat(64)}]});
    let wire = run(request(&[99.0, 108.0, 126.0, 400.0], &[3], sanitation)).into_wire();
    let qualification = &wire["scientificQualification"];
    assert_eq!(qualification["status"], "qualified_in_scope");
    assert_eq!(qualification["coverage"], "conditional");
    let limitation = qualification["limitations"][0].as_str().unwrap();
    assert!(limitation.contains("afastam a cobertura nominal"), "{limitation}");
    assert_eq!(wire["meanInterval"]["count"], 3);
}

#[test]
fn the_runtime_sanitation_must_match_the_excluded_rows_and_the_act_refs() {
    let refused = |wire: Value| Command::decode(Method::Factors, wire).unwrap_err().to_string();
    // An exclusion the scope calls "none" is never silently accepted.
    let error = refused(request(&[99.0, 108.0, 126.0, 400.0], &[3], json!({"kind": "none"})));
    assert!(error.contains("Saneamento"), "{error}");
    // An exclusion whose act is not among the refs.
    let mut wire = request(
        &[99.0, 108.0, 126.0, 400.0],
        &[3],
        json!({"kind": "chauvenet_confirmed_prefix", "exclusions": [
        {"elementId": "E3", "actId": "12345678-1234-4234-8234-1234567890aa", "actHash": "b".repeat(64)}]}),
    );
    wire["scope"]["actRefs"] = json!([]);
    assert!(refused(wire).contains("Saneamento"));
    // 1.1.0 always declares the sanitation; 1.0.0 never does.
    let mut wire = request(&[99.0, 108.0, 126.0], &[], json!({"kind": "none"}));
    wire["scope"].as_object_mut().unwrap().remove("sanitation");
    assert!(refused(wire).contains("Saneamento"));
    let mut wire = request(&[99.0, 108.0, 126.0], &[], json!({"kind": "none"}));
    wire["mean_interval_contract"] = json!(mean_interval::historical_contract());
    wire["family_ref"] = json!(mean_interval::historical_family_ref());
    assert!(refused(wire).contains("Saneamento"));
    // Contract and family of different versions are unknown.
    let mut wire = request(&[99.0, 108.0, 126.0], &[], json!({"kind": "none"}));
    wire["family_ref"] = json!(mean_interval::historical_family_ref());
    assert!(refused(wire).contains("desconhecidos"));
}

#[test]
fn out_of_scope_results_stay_evidence_with_their_named_reason() {
    let cases = [
        ("legacy_ic_criterion", "critério legado"),
        ("exclusion_without_act", "sem ato F4"),
        ("reintroduction_without_new_analysis", "Reintrodução sem nova análise"),
        ("stale_preview", "Prévia obsoleta"),
    ];
    for (code, text) in cases {
        let sanitation = json!({"kind": "out_of_scope", "reason": code, "elementIds": ["E3"]});
        let recognized = run(request(&[99.0, 108.0, 126.0, 400.0], &[3], sanitation));
        let refusal = recognized.adoption_basis(SUBJECT).unwrap_err().to_string();
        assert!(refusal.contains(text), "{code}: {refusal}");
        let wire = recognized.into_wire();
        assert_eq!(wire["classification"], "limited_mean_interval");
        assert_eq!(wire["scientificQualification"]["outOfScope"], json!([code]));
        assert_eq!(wire["meanInterval"]["precision"]["qualifiedGrade"], Value::Null);
        assert_eq!(wire["eligibility"]["pointAdoption"], false);
    }
    // s = 0 keeps its own reason.
    let degenerate = run(request(&[100.0, 100.0, 100.0], &[], json!({"kind": "none"})));
    let refusal = degenerate.adoption_basis(SUBJECT).unwrap_err().to_string();
    assert!(refusal.contains("Desvio-padrão amostral nulo"), "{refusal}");
    // A paradigm without sustained correspondence stays evidence.
    let mut wire = request(&[99.0, 108.0, 126.0], &[], json!({"kind": "none"}));
    wire["preparation"]["reference"]["kind"] = json!("paradigm_situation");
    wire["preparation"]["reference"]["id"] = json!("12345678-1234-4234-8234-123456789004");
    let refusal = run(wire).adoption_basis(SUBJECT).unwrap_err().to_string();
    assert!(refusal.contains("paradigma"), "{refusal}");
}
