//! Contract 1.0.0 of the IC80 candidate, kept as history: its results stay evidence and are
//! recognized as prior to the qualification of #47 (see `factor_mean_interval_qualification`).
use aimob_engine::canonical::canonical_hash;
use aimob_engine::{
    factors::mean_interval,
    methods::{Command, Method, RecognizedResult},
};
use serde_json::{Value, json};
fn request(prices: &[f64]) -> Value {
    let elements:Vec<_>=prices.iter().enumerate().map(|(i,price)|json!({
        "id":format!("E{i}"),"observedValue":price,"values":{"price":price,"area":10.0},
        "texts":{"region":"DEMO","typology":"DEMO"},"dataNature":"transaction",
        "collectedAt":"2026-10-01","source":"Exemplo matemático sintético independente",
        "excluded":false,"justification":"","baseValue":10,
        "assignment":{"elementId":format!("E{i}"),"offer":{"value":1,"justification":"Transação sintética sem desconto de anúncio aplicado explicitamente."},"factors":[]}
    })).collect();
    let sample:Vec<_>=elements.iter().map(|e|json!({"id":e["id"],"values":e["values"],"texts":e["texts"],"dataNature":e["dataNature"],"collectedAt":e["collectedAt"],"source":e["source"],"excluded":false,"justification":""})).collect();
    let mut wire = json!({"sources_contract":{"version":"1.0.0","sha256":"660bfee68ddad8bbd5ed7191cd0d5a419f4d36660e7dfa7db331e5960ff53bf2"},
      "homogenization_contract":{"version":"1.0.1","sha256":"530d37b78d5734f12a08e8df8da7abeb46ca13f04bf477f69c33532879f8c9ec"},
      "mean_interval_contract":mean_interval::historical_contract(),
      "family_ref":mean_interval::historical_family_ref(),
      "attribute_units":{"price":"BRL/m2","area":"m2"},"text_keys":["region","typology"],
      "preparation":{"subjectId":"12345678-1234-4234-8234-123456789abc","referenceDate":"2026-10-06",
        "contextKeys":{"regionKey":"region","typologyKey":"typology"},
        "reference":{"kind":"appraised_property","id":"12345678-1234-4234-8234-123456789abc","designation":"Referência matemática DEMO","values":{"area":10},"texts":{"region":"DEMO","typology":"DEMO"},"justification":"Referência explicitamente congelada no exemplo matemático sintético."},
        "priceBasis":{"dependentKey":"price","label":"Preço observado","unit":"BRL/m2","category":{"kind":"unit","baseKey":"area","currencyUnit":"BRL","baseUnit":"m2"},"baseLabel":"Área","referenceBase":10,"source":"Base declarada no exemplo matemático sintético, sem qualificação."},
        "canonicalSampleHash":canonical_hash(&json!(sample)).unwrap(),"elements":elements,"sourceVersions":[]}});
    wire["scope"] = json!({"currentHead":{"appraisalId":"12345678-1234-4234-8234-123456789001","revision":1,"documentHash":"a".repeat(64),"canonicalSampleHash":wire["preparation"]["canonicalSampleHash"]},"actRefs":[],"receiptRefs":[],"factorTreatment":"not_established"});
    wire
}

#[test]
fn an_independent_df2_mean_interval_is_limited_evidence_without_point_or_interval_adoption() {
    assert_eq!(
        mean_interval::historical_contract().sha256,
        "6673790e59589fea74975645906c6687ef6bb02a925d4f713c7fe8c3602a44de"
    );
    assert_eq!(
        mean_interval::historical_family_ref().family_hash,
        "3089f4820c118b60007abac6087ef580cb86e2aaf4860e505b9ba2846eb3d52a"
    );
    let wire = request(&[99.0, 108.0, 126.0]);
    let original = wire.clone();
    let recognized = Command::decode(Method::Factors, wire).unwrap().execute().unwrap();
    let evidence =
        recognized.factor_document_evidence("12345678-1234-4234-8234-123456789abc").unwrap();
    if let Ok(folder) = std::env::var("AIMOB_F5_CAPTURE_FOLDER") {
        std::fs::create_dir_all(&folder).unwrap();
        for (name, value) in [
            ("contract", serde_json::to_value(mean_interval::historical_contract()).unwrap()),
            ("family-ref", serde_json::to_value(mean_interval::historical_family_ref()).unwrap()),
            ("synthetic-df2-request", original.clone()),
            ("synthetic-df2-document-evidence", serde_json::to_value(&evidence).unwrap()),
        ] {
            std::fs::write(
                std::path::Path::new(&folder).join(format!("{name}.json")),
                serde_json::to_string_pretty(&value).unwrap(),
            )
            .unwrap();
        }
    }
    assert_eq!(evidence.status, "evidence_only_unqualified");
    let components = evidence.mean_interval;
    assert_eq!(components["state"], "computed_limited");
    assert!((components["center"]["value"].as_f64().unwrap() - 111.0).abs() < 1e-9);
    assert!((components["sampleVariance"]["value"].as_f64().unwrap() - 189.0).abs() < 1e-9);
    assert!((components["quantile"]["value"].as_f64().unwrap() - 1.8856180831641267).abs() < 5e-12);
    assert!((components["halfWidth"]["value"].as_f64().unwrap() - 14.966629547095766).abs() < 1e-9);
    assert!(
        (components["originalRelativeWidthPercent"]["value"].as_f64().unwrap()
            - 26.966900084857235)
            .abs()
            < 1e-9
    );
    assert_eq!(components["precision"]["candidateGrade"], "III");
    assert_eq!(components["precision"]["qualifiedGrade"], Value::Null);
    assert_eq!(evidence.scientific_qualification["status"], "not_established");
    assert_eq!(evidence.eligibility["pointAdoption"], false);
    assert_eq!(evidence.eligibility["intervalAdoption"], false);
    assert!(recognized.adoption_basis("12345678-1234-4234-8234-123456789abc").is_err());
    assert!(recognized.factor_document_evidence("other-subject").is_err());
    let result = recognized.into_wire();
    if let Ok(folder) = std::env::var("AIMOB_F5_CAPTURE_FOLDER") {
        std::fs::write(
            std::path::Path::new(&folder).join("synthetic-df2-result-native.json"),
            serde_json::to_string_pretty(&result).unwrap(),
        )
        .unwrap();
    }
    assert_eq!(result["engine_version"], "4.0.0");
    assert_eq!(result["classification"], "limited_mean_interval");
    assert_eq!(result["preparation"], original["preparation"]);
    assert_eq!(result["scope"], original["scope"]);
    assert_eq!(result["meanInterval"]["candidateInterval"]["nominalConfidence"], 0.8);
    assert_eq!(result["meanInterval"]["intersection"]["inheritsCoverage"], false);
    assert!(result.get("preview").is_none());
    assert!(result.get("adopted_value").is_none());
    assert_eq!(
        RecognizedResult::decode(Method::Factors, result.clone()).unwrap().into_wire(),
        result
    );
}

#[test]
fn native_numeric_identity_is_closed() {
    let mut forged = Command::decode(Method::Factors, request(&[100.0, 100.0, 100.0]))
        .unwrap()
        .execute()
        .unwrap()
        .into_wire();
    forged["meanInterval"]["sampleVariance"]["value"] = json!(-0.0);
    assert!(
        RecognizedResult::decode(Method::Factors, forged).is_err(),
        "signed zero must not rewrite native producer identity"
    );
}
#[test]
fn runtime_scope_refs_use_canonical_distinct_ids() {
    let mut duplicated = request(&[99.0, 108.0, 126.0]);
    duplicated["scope"]["actRefs"] = json!([{"id":"abcdefab-1234-4234-8234-123456789abc","hash":"a".repeat(64)},{"id":"ABCDEFAB-1234-4234-8234-123456789ABC","hash":"b".repeat(64)}]);
    assert!(
        Command::decode(Method::Factors, duplicated).is_err(),
        "semantic duplicate UUIDs cannot appear as distinct runtime facts"
    );
}

#[test]
fn nested_preparation_objects_are_not_normalized_from_sequences() {
    let original = request(&[99.0, 108.0, 126.0]);
    for (pointer, fields) in [
        (
            "/preparation/priceBasis",
            vec![
                "dependentKey",
                "label",
                "unit",
                "category",
                "baseLabel",
                "referenceBase",
                "source",
            ],
        ),
        (
            "/preparation/reference",
            vec!["kind", "id", "designation", "values", "texts", "justification"],
        ),
        ("/preparation/contextKeys", vec!["regionKey", "typologyKey"]),
        ("/preparation/elements/0/assignment", vec!["elementId", "offer", "factors"]),
        ("/preparation/elements/0/assignment/offer", vec!["value", "justification"]),
    ] {
        let mut sequence = original.clone();
        let object = original.pointer(pointer).unwrap();
        *sequence.pointer_mut(pointer).unwrap() =
            Value::Array(fields.iter().map(|field| object[*field].clone()).collect());
        assert!(
            Command::decode(Method::Factors, sequence).is_err(),
            "sequence accepted as object at {pointer}"
        );
    }
}

fn executed(prices: &[f64]) -> Value {
    Command::decode(Method::Factors, request(prices)).unwrap().execute().unwrap().into_wire()
}

fn sample_prices(input: &Value) -> Vec<f64> {
    match input["kind"].as_str().unwrap() {
        "literal" => input["prices"]
            .as_array()
            .unwrap()
            .iter()
            .map(|value| value.as_f64().unwrap())
            .collect(),
        "integer_sequence" => (0..input["count"].as_u64().unwrap())
            .map(|index| {
                input["first"].as_f64().unwrap() + input["step"].as_f64().unwrap() * index as f64
            })
            .collect(),
        "repeated_blocks" => input["blocks"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|block| {
                std::iter::repeat_n(
                    block["value"].as_f64().unwrap(),
                    block["count"].as_u64().unwrap() as usize,
                )
            })
            .collect(),
        kind => panic!("unrecognized independent input recipe: {kind}"),
    }
}

fn approximate(actual: &Value, reference: &Value, quantile: bool, label: &str) {
    let actual = actual.as_f64().unwrap_or_else(|| panic!("missing component {label}: {actual}"));
    let expected = reference.as_str().unwrap().parse::<f64>().unwrap();
    let tolerance = if quantile { 5e-12 } else { 1e-9_f64.max(1e-12 * expected.abs()) };
    assert!(
        (actual - expected).abs() <= tolerance,
        "{label}: {actual:.17e} vs {expected:.17e}, tolerance {tolerance}"
    );
}

fn compare_cell(cell: &Value) -> Value {
    let result = executed(&sample_prices(&cell["sampleInput"]));
    let components = &result["meanInterval"];
    let reference = &cell["numericReference"];
    let label = cell["id"].as_str().unwrap();
    assert_eq!(components["count"], cell["n"], "{label} active count");
    for field in ["center", "sampleVariance", "sampleStandardDeviation", "quantile"] {
        approximate(
            &components[field]["value"],
            &reference[field],
            field == "quantile",
            &format!("{label}.{field}"),
        );
    }
    approximate(&components["profileBand"]["lower"], &reference["field"]["lower"], false, label);
    approximate(&components["profileBand"]["upper"], &reference["field"]["upper"], false, label);
    if cell["intervalStateExpectation"] == "unavailable_zero_dispersion" {
        assert_eq!(components["state"], "degenerate");
        for field in ["halfWidth", "originalRelativeWidthPercent"] {
            assert_eq!(components[field]["value"], Value::Null);
        }
        for field in ["candidateInterval", "intersection"] {
            assert_eq!(components[field]["state"], "unavailable");
            assert_eq!(components[field]["lower"], Value::Null);
            assert_eq!(components[field]["upper"], Value::Null);
        }
        assert_eq!(components["precision"]["candidateGrade"], Value::Null);
    } else {
        assert_eq!(components["state"], "computed_limited", "{label}");
        for field in ["halfWidth", "originalRelativeWidthPercent"] {
            approximate(
                &components[field]["value"],
                &reference[field],
                false,
                &format!("{label}.{field}"),
            );
        }
        for (field, oracle) in [("candidateInterval", "interval"), ("intersection", "intersection")]
        {
            for bound in ["lower", "upper"] {
                approximate(
                    &components[field][bound],
                    &reference[oracle][bound],
                    false,
                    &format!("{label}.{field}.{bound}"),
                );
            }
        }
    }
    assert_eq!(components["intersection"]["inheritsCoverage"], false);
    assert_eq!(components["precision"]["qualifiedGrade"], Value::Null);
    assert_eq!(result["scientificQualification"]["status"], "not_established");
    for field in ["pointAdoption", "intervalAdoption", "precision", "reportConclusion"] {
        assert_eq!(result["eligibility"][field], false, "{label}.{field}");
    }
    result
}

#[test]
fn independent_fraction_decimal_corpus_covers_thirteen_df_through_the_public_pipeline() {
    let corpus: Value =
        serde_json::from_str(include_str!("fixtures/factors/f5-independent-oracles.json")).unwrap();
    assert_eq!(corpus["productObserved"], false);
    let cells = corpus["numericCells"].as_array().unwrap();
    assert_eq!(cells.len(), 16);
    for cell in cells {
        compare_cell(cell);
    }
}

#[test]
fn precision_uses_original_width_with_independent_neighbors_at_thirty_forty_fifty() {
    let corpus: Value =
        serde_json::from_str(include_str!("fixtures/factors/f5-independent-oracles.json")).unwrap();
    let cells = corpus["widthBoundaryCells"].as_array().unwrap();
    assert_eq!(cells.len(), 9);
    for cell in cells {
        let result = compare_cell(cell);
        let threshold = cell["id"].as_str().unwrap().split('-').nth(1).unwrap();
        let expected = match (threshold, cell["expectedSeparatedSide"].as_str()) {
            ("30", Some("below")) => Some("III"),
            ("30", Some("above")) | ("40", Some("below")) => Some("II"),
            ("40", Some("above")) | ("50", Some("below")) => Some("I"),
            ("50", Some("above")) => Some("not_enquadrado"),
            (_, None) => None, // Decimal target does not assert exact native machine equality.
            unexpected => panic!("unrecognized separated boundary: {unexpected:?}"),
        };
        if let Some(expected) = expected {
            assert_eq!(
                result["meanInterval"]["precision"]["candidateGrade"], expected,
                "{}",
                cell["id"]
            );
        }
    }
    let wide = executed(&[1.0, 2.0, 100.0]);
    assert_eq!(wide["meanInterval"]["precision"]["candidateGrade"], "not_enquadrado");
    assert!(
        wide["meanInterval"]["originalRelativeWidthPercent"]["value"].as_f64().unwrap() > 360.0
    );
    assert_eq!(
        wide["meanInterval"]["intersection"]["lower"],
        wide["meanInterval"]["profileBand"]["lower"]
    );
    assert_eq!(
        wide["meanInterval"]["intersection"]["upper"],
        wide["meanInterval"]["profileBand"]["upper"]
    );
}

#[test]
fn count_and_unavailable_homogenization_do_not_fabricate_intervals() {
    for (prices, state) in
        [(vec![99.0, 108.0], "insufficient"), (vec![100.0; 20001], "numerically_unavailable")]
    {
        let result = executed(&prices);
        let mean = &result["meanInterval"];
        assert_eq!(mean["state"], state);
        assert_eq!(mean["quantile"]["state"], "unavailable");
        assert_eq!(mean["quantile"]["value"], Value::Null);
        assert_eq!(mean["candidateInterval"]["state"], "unavailable");
        assert_eq!(mean["precision"]["candidateGrade"], Value::Null);
        assert!(mean["center"]["value"].as_f64().is_some());
    }
    let mut wire = request(&[1e-300; 3]);
    wire["preparation"]["elements"][0]["assignment"]["offer"]["value"] = json!(1e-28);
    let result = Command::decode(Method::Factors, wire).unwrap().execute().unwrap().into_wire();
    assert_eq!(result["homogenizationEvidence"]["homogenization"]["state"], "unavailable");
    assert_eq!(result["meanInterval"]["state"], "input_unavailable");
    assert_eq!(result["meanInterval"]["count"], 3);
    for field in ["center", "quantile", "halfWidth", "originalRelativeWidthPercent"] {
        assert_eq!(result["meanInterval"][field]["value"], Value::Null);
    }
}

/// What the adoption domain transcribes: the two limits are missing together, with the reason.
#[test]
fn a_missing_limit_always_carries_the_reason_of_its_interval() {
    let representable =
        "Componente não representável ou fora do domínio; sem clipping/zero fabricado.";
    let few = "Domínio operacional exige n3..20000; tamanho não qualifica a amostra.";
    let constant =
        "Preços constantes/s0; IC elegível não estabelecido, sem intervalo zero fabricado.";
    let cases: [(&[f64], [Option<&str>; 3]); 4] = [
        (&[99.0, 108.0, 126.0], [None, None, None]),
        (&[99.0, 108.0], [Some(few), None, Some(few)]),
        (&[100.0; 3], [Some(constant), None, Some(constant)]),
        (
            &[1.6e308, 1.7e308, 1.75e308],
            [None, Some("Campo B não representável; não substitui o IC."), Some(representable)],
        ),
    ];
    for (prices, reasons) in cases {
        let mean = &executed(prices)["meanInterval"];
        for (field, reason) in
            ["candidateInterval", "profileBand", "intersection"].into_iter().zip(reasons)
        {
            let interval = &mean[field];
            assert_eq!(interval["reason"], json!(reason), "{field} {prices:?}");
            for limit in ["lower", "upper"] {
                assert_eq!(interval[limit].is_null(), reason.is_some(), "{field} {prices:?}");
            }
        }
    }
}

#[test]
fn nonrepresentable_variance_or_band_retains_only_available_components() {
    let tiny = executed(&[1e-300, 2e-300, 3e-300]);
    assert_eq!(tiny["meanInterval"]["sampleVariance"]["state"], "unavailable");
    assert_eq!(tiny["meanInterval"]["sampleVariance"]["value"], Value::Null);
    assert_eq!(tiny["meanInterval"]["sampleStandardDeviation"]["state"], "computed");
    assert_eq!(tiny["meanInterval"]["state"], "computed_limited");
    let result = executed(&[1.3e308, 1.4e308, 1.5e308]);
    let components = &result["meanInterval"];
    assert_eq!(components["state"], "computed_limited");
    assert_eq!(components["sampleVariance"]["state"], "unavailable");
    assert_eq!(components["sampleVariance"]["value"], Value::Null);
    assert_eq!(components["sampleStandardDeviation"]["state"], "computed");
    assert_eq!(components["candidateInterval"]["state"], "computed");
    assert!(
        components["sampleVariance"]["reason"].as_str().is_some_and(|reason| !reason.is_empty())
    );
    let result = executed(&[1.6e308, 1.7e308, 1.75e308]);
    let components = &result["meanInterval"];
    assert_eq!(components["state"], "numerically_unavailable");
    assert_eq!(components["center"]["state"], "computed");
    assert_eq!(components["profileBand"]["state"], "unavailable");
    assert_eq!(components["profileBand"]["upper"], Value::Null);
    assert_eq!(components["intersection"]["state"], "unavailable");
    for field in ["pointAdoption", "intervalAdoption", "precision", "reportConclusion"] {
        assert_eq!(result["eligibility"][field], false);
    }
}

#[test]
fn current_exclusions_and_paradigm_context_never_become_internal_selection_or_conversion() {
    let mut wire = request(&[99.0, 108.0, 126.0, 999.0]);
    wire["preparation"]["elements"][3]["excluded"] = json!(true);
    wire["preparation"]["elements"][3]["justification"] =
        json!("Exclusão profissional DEMO já existente no estado atual auditado.");
    let sample: Vec<_> = wire["preparation"]["elements"].as_array().unwrap().iter().map(|row| json!({"id":row["id"],"values":row["values"],"texts":row["texts"],"dataNature":row["dataNature"],"collectedAt":row["collectedAt"],"source":row["source"],"excluded":row["excluded"],"justification":row["justification"]})).collect();
    let sample_hash = canonical_hash(&json!(sample)).unwrap();
    wire["preparation"]["canonicalSampleHash"] = json!(sample_hash);
    wire["scope"]["currentHead"]["canonicalSampleHash"] = json!(sample_hash);
    wire["scope"]["actRefs"] =
        json!([{"id":"12345678-1234-4234-8234-123456789002","hash":"b".repeat(64)}]);
    wire["scope"]["receiptRefs"] =
        json!([{"id":"12345678-1234-4234-8234-123456789003","hash":"c".repeat(64)}]);
    wire["preparation"]["reference"]["kind"] = json!("paradigm_situation");
    wire["preparation"]["reference"]["id"] = json!("12345678-1234-4234-8234-123456789004");
    let original = wire.clone();
    let recognized = Command::decode(Method::Factors, wire).unwrap().execute().unwrap();
    assert!(recognized.adoption_basis("12345678-1234-4234-8234-123456789abc").is_err());
    let result = recognized.into_wire();
    assert_eq!(result["preparation"], original["preparation"]);
    assert_eq!(result["scope"], original["scope"]);
    assert_eq!(result["meanInterval"]["activeIds"], json!(["E0", "E1", "E2"]));
    assert_eq!(result["meanInterval"]["count"], 3);
    assert!((result["meanInterval"]["center"]["value"].as_f64().unwrap() - 111.0).abs() < 1e-9);
    assert_eq!(result["meanInterval"]["target"]["correspondence"], "unqualified_paradigm");
    assert_eq!(result["meanInterval"]["target"]["conversion"], "not_performed");
    assert_eq!(
        result["meanInterval"]["target"]["priceBasis"],
        original["preparation"]["priceBasis"]
    );
    assert_eq!(result["meanInterval"]["foundation"]["actualGrade"], Value::Null);
    assert_eq!(result["meanInterval"]["foundation"]["favorableCeiling"], Value::Null);
    assert_eq!(result["scientificQualification"]["status"], "not_established");
    assert!(result.get("preview").is_none());
}

#[test]
fn exact_envelopes_components_hashes_and_unknown_fields_are_closed() {
    let original = request(&[99.0, 108.0, 126.0]);
    let result =
        Command::decode(Method::Factors, original.clone()).unwrap().execute().unwrap().into_wire();
    for (pointer, replacement) in [
        ("/engine_version", json!("3.0.0")),
        ("/classification", json!("limited_homogenization")),
        ("/input_hash", json!("0".repeat(64))),
        ("/subject_property_id", json!("12345678-1234-4234-8234-123456789000")),
        ("/mean_interval_contract/sha256", json!("0".repeat(64))),
        ("/family_ref/familyHash", json!("0".repeat(64))),
        (
            "/homogenization_contract/sha256",
            json!("86a1ba2c6ab32ae5b9e6024f9ec0ad8e23cc941814854e92496ab77962a0b023"),
        ),
        ("/scope/currentHead/documentHash", json!("0".repeat(64))),
        ("/scope/currentHead/canonicalSampleHash", json!("0".repeat(64))),
        ("/scope/factorTreatment", json!("qualified")),
        ("/preparation/reference/designation", json!("Referência adulterada")),
        ("/homogenizationEvidence/input_hash", json!("0".repeat(64))),
        ("/homogenizationEvidence/homogenization/elements/0/homogenizedValue", json!(999.0)),
        ("/meanInterval/center/value", json!(999.0)),
        ("/meanInterval/quantile/value", json!(0.0)),
        ("/meanInterval/candidateInterval/upper", json!(111.0)),
        ("/meanInterval/intersection/inheritsCoverage", json!(true)),
        ("/meanInterval/originalRelativeWidthPercent/value", json!(30.0)),
        ("/meanInterval/precision/qualifiedGrade", json!("III")),
        ("/meanInterval/foundation/actualGrade", json!("III")),
        ("/meanInterval/foundation/favorableCeiling", json!("III")),
        ("/meanInterval/target/conversion", json!("inverse_additive")),
        ("/scientificQualification/status", json!("established")),
        ("/eligibility/pointAdoption", json!(true)),
        ("/eligibility/intervalAdoption", json!(true)),
        ("/eligibility/reportConclusion", json!(true)),
    ] {
        let mut forged = result.clone();
        *forged.pointer_mut(pointer).unwrap() = replacement;
        assert!(RecognizedResult::decode(Method::Factors, forged).is_err(), "forged {pointer}");
    }
    for pointer in [
        "",
        "/scope",
        "/scope/currentHead",
        "/family_ref",
        "/mean_interval_contract",
        "/preparation/reference",
        "/meanInterval",
        "/meanInterval/candidateInterval",
        "/meanInterval/precision",
        "/meanInterval/foundation",
        "/meanInterval/target",
        "/homogenizationEvidence",
        "/scientificQualification",
        "/eligibility",
    ] {
        let mut forged = result.clone();
        forged
            .pointer_mut(pointer)
            .unwrap()
            .as_object_mut()
            .unwrap()
            .insert("unknown".into(), Value::Null);
        assert!(
            RecognizedResult::decode(Method::Factors, forged).is_err(),
            "unknown result {pointer}"
        );
        if let Some(object) = original.pointer(pointer).and_then(Value::as_object) {
            let mut forged = original.clone();
            *forged.pointer_mut(pointer).unwrap() = json!(object);
            forged
                .pointer_mut(pointer)
                .unwrap()
                .as_object_mut()
                .unwrap()
                .insert("unknown".into(), Value::Null);
            assert!(Command::decode(Method::Factors, forged).is_err(), "unknown request {pointer}");
        }
    }
    for field in result.as_object().unwrap().keys() {
        let mut forged = result.clone();
        forged.as_object_mut().unwrap().remove(field);
        assert!(RecognizedResult::decode(Method::Factors, forged).is_err(), "missing {field}");
    }
    let mut f2_request = original;
    for field in ["mean_interval_contract", "family_ref", "scope"] {
        f2_request.as_object_mut().unwrap().remove(field);
    }
    let f2 = Command::decode(Method::Factors, f2_request).unwrap().execute().unwrap();
    assert!(f2.factor_document_evidence("12345678-1234-4234-8234-123456789abc").is_err());
}

fn pending_source() -> Value {
    use aimob_engine::factors::source_contract::{
        ScientificQualification, SourceDocument, assess_application,
    };
    let document = json!({"title":"Fonte DEMO pendente","origin":"author_study","authorEntity":"Autor DEMO","methodology":"Descrição DEMO","sampling":"Amostragem DEMO","calculations":"Cálculos DEMO","composition":"additive_with_separate_offer","applicationField":{"characteristics":[{"key":"area","minimum":0.0,"maximum":2.0,"inputField":null}],"typologies":["DEMO"],"regions":["DEMO"],"validFrom":"","validUntil":""},"ascertainedAt":"","reviewedAt":"","conditions":"","limitations":"","evidenceRefs":[]});
    let typed: SourceDocument = serde_json::from_value(document.clone()).unwrap();
    let publication = json!({"sourceId":"source-DEMO","version":1,"scope":"organization","appraisalId":null,"document":document,"evidenceSnapshots":[],"actorId":"actor-DEMO","recordedAt":"2026-10-06T15:00:00Z"});
    let mut source = publication.clone();
    source["hash"] = json!(canonical_hash(&publication).unwrap());
    source["application"] = json!(assess_application(&typed, &[]));
    source["scientificQualification"] = json!(ScientificQualification::not_established());
    source
}

#[test]
fn declared_offers_are_used_and_pending_sources_do_not_qualify_or_impute_prices() {
    let mut offers = request(&[110.0, 120.0, 140.0]);
    for row in offers["preparation"]["elements"].as_array_mut().unwrap() {
        row["assignment"]["offer"]["value"] = json!(0.9);
    }
    let result = Command::decode(Method::Factors, offers).unwrap().execute().unwrap().into_wire();
    assert!((result["meanInterval"]["center"]["value"].as_f64().unwrap() - 111.0).abs() < 1e-9);
    assert_eq!(
        result["homogenizationEvidence"]["homogenization"]["elements"][0]["homogenizedValue"],
        99.0
    );
    assert_eq!(result["meanInterval"]["target"]["conversion"], "not_performed");

    let source = pending_source();
    let mut wire = request(&[99.0, 108.0, 126.0]);
    wire["preparation"]["sourceVersions"] = json!([source.clone()]);
    wire["preparation"]["elements"][0]["assignment"]["factors"] = json!([{"characteristicKey":"area","value":0.95,"sourceRef":{"sourceId":"source-DEMO","version":1,"hash":source["hash"]}}]);
    let result =
        Command::decode(Method::Factors, wire.clone()).unwrap().execute().unwrap().into_wire();
    assert_eq!(result["preparation"], wire["preparation"]);
    assert_eq!(result["homogenizationEvidence"]["homogenization"]["state"], "unavailable");
    assert_eq!(result["meanInterval"]["state"], "input_unavailable");
    assert_eq!(result["meanInterval"]["candidateInterval"]["state"], "unavailable");
    assert_eq!(result["preparation"]["sourceVersions"][0]["application"]["state"], "pending");
    assert_eq!(result["scientificQualification"]["status"], "not_established");

    for (pointer, fields) in [
        (
            "/preparation/sourceVersions/0",
            vec![
                "sourceId",
                "version",
                "scope",
                "appraisalId",
                "document",
                "evidenceSnapshots",
                "actorId",
                "recordedAt",
                "hash",
                "application",
                "scientificQualification",
            ],
        ),
        (
            "/preparation/sourceVersions/0/document",
            vec![
                "title",
                "origin",
                "authorEntity",
                "methodology",
                "sampling",
                "calculations",
                "composition",
                "applicationField",
                "ascertainedAt",
                "reviewedAt",
                "conditions",
                "limitations",
                "evidenceRefs",
            ],
        ),
        (
            "/preparation/sourceVersions/0/document/applicationField",
            vec!["characteristics", "typologies", "regions", "validFrom", "validUntil"],
        ),
        (
            "/preparation/sourceVersions/0/document/applicationField/characteristics/0",
            vec!["key", "minimum", "maximum", "inputField"],
        ),
        ("/preparation/sourceVersions/0/application", vec!["state", "reasons"]),
        ("/preparation/sourceVersions/0/scientificQualification", vec!["status", "reasons"]),
        (
            "/preparation/elements/0/assignment/factors/0",
            vec!["characteristicKey", "value", "sourceRef"],
        ),
        (
            "/preparation/elements/0/assignment/factors/0/sourceRef",
            vec!["sourceId", "version", "hash"],
        ),
    ] {
        let mut forged = wire.clone();
        let object = wire.pointer(pointer).unwrap();
        *forged.pointer_mut(pointer).unwrap() =
            Value::Array(fields.iter().map(|field| object[*field].clone()).collect());
        assert!(Command::decode(Method::Factors, forged).is_err(), "source sequence at {pointer}");
    }
}
