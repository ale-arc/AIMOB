use aimob_engine::methods::{Command, Method};
use serde_json::{Value, json};
#[test]
fn completed_region_memory_with_invalid_variance_design_or_quantile_is_refused() {
    let mut wire = request("log");
    wire["lognormal_interval_contract"] =
        serde_json::to_value(aimob_engine::linear::lognormal_interval::contract()).unwrap();
    let result = Command::decode(Method::Regression, wire).unwrap().execute().unwrap().into_wire();
    for (group, key, value) in [
        ("inputs", "residual_variance_ln", -1.),
        ("inputs", "design_variance", -1.),
        ("quantiles", "chi_squared_05", 0.),
    ] {
        let mut damaged = result.clone();
        damaged["projections"][0]["lognormal_mean_interval"][group][key] = json!(value);
        assert!(
            aimob_engine::methods::RecognizedResult::decode(Method::Regression, damaged).is_err(),
            "{group}.{key}"
        );
    }
}
fn request(scale: &str) -> Value {
    // Independent n8 orthogonal design: eta=ln100, s²=ln4, v=1/8, nu6.
    let x = [-1., -1., -1., -1., 1., 1., 1., 1.];
    let r = [-1., -1., 1., 1., -1., -1., 1., 1.];
    let amplitude = (3. * 4_f64.ln() / 4.).sqrt();
    let rows: Vec<_> = x
        .iter()
        .zip(r)
        .map(|(x, r)| json!({"x":x,"y":(100_f64.ln()+0.2*x+amplitude*r).exp()}))
        .collect();
    json!({"rows":rows,"element_ids":["a","b","c","d","e","f","g","h"],"dependent_variable":"y","dependent_transformation":scale,"independent_variables":["x"],
      "numerical_contract":aimob_engine::linear::least_squares::numerical_contract(),"retransformation_contract":aimob_engine::linear::retransformation::contract(),
      "inference_contract":aimob_engine::linear::inference_scope::contract(),
      "retransformation_method":"lognormal_mean","retransformation_assumptions":{"normalErrorJustification":"Normalidade declarada com fonte específica para o escopo.","constantVarianceJustification":"Variância constante declarada com fonte específica."},
      "projections":[{"subject_property_id":"subject","designation":"Imóvel","values":{"x":0}}],"confidence_level":0.8})
}
#[test]
fn a_declared_lognormal_interval_contract_must_be_recognized() {
    let mut wire = request("log");
    wire["lognormal_interval_contract"] = json!({"version":"1.0.0","sha256":"adulterado"});
    assert!(Command::decode(Method::Regression, wire).is_err());
}

#[test]
fn the_independent_joint_region_estimates_the_mean_without_borrowing_the_prediction_interval() {
    let mut wire = request("log");
    wire["lognormal_interval_contract"] =
        serde_json::to_value(aimob_engine::linear::lognormal_interval::contract()).unwrap();
    let result = Command::decode(Method::Regression, wire).unwrap().execute().unwrap().into_wire();
    let projection = &result["projections"][0];
    let evidence = &projection["lognormal_mean_interval"];
    assert!((projection["point_estimate"].as_f64().unwrap() - 200.).abs() < 5e-7);
    assert!((evidence["bounds"]["low"].as_f64().unwrap() - 61.96433320780847).abs() < 5e-7);
    assert!(
        (evidence["bounds"]["high"].as_f64().unwrap() - 2855.8815980424592).abs()
            < 5e-7 + 1e-9 * 2855.8815980424592
    );
    assert!(
        (projection["prediction_interval"]["low"].as_f64().unwrap() - 16.562767532116617).abs()
            < 5e-7
    );
    assert!(
        (projection["prediction_interval"]["high"].as_f64().unwrap() - 603.763832379411).abs()
            < 5e-7
    );
    assert_eq!(evidence["target"], "original_conditional_arithmetic_mean");
    assert_eq!(evidence["nominal_confidence_level"], 0.8);
    assert_eq!(evidence["marginal_confidence_level"], 0.9);
    assert_eq!(evidence["coverage_lower_bound"], 0.8);
    assert_eq!(evidence["alpha_eta"], 0.1);
    assert_eq!(evidence["alpha_variance"], 0.1);
    assert_eq!(evidence["eligibility"]["adoption"], false);
    assert_eq!(evidence["eligibility"]["precision"], false);
    assert!(projection["confidence_interval"].is_null());
    assert!(projection["precision_grade"].is_null());
}

#[test]
fn a_current_mean_interval_producer_requires_the_leaf_and_historical_mean_stays_point_only() {
    let old_wire = request("log");
    let historical = Command::decode(Method::Regression, old_wire.clone())
        .unwrap()
        .execute()
        .unwrap()
        .into_wire();
    // Offline: the numerical/retransformation producer is 2.10 with or without the leaf.
    assert_eq!(historical["engine_version"], "2.10.0");
    assert!(historical["projections"][0].get("lognormal_mean_interval").is_none());
    let mut wire = old_wire;
    wire["lognormal_interval_contract"] =
        serde_json::to_value(aimob_engine::linear::lognormal_interval::contract()).unwrap();
    let current = Command::decode(Method::Regression, wire).unwrap().execute().unwrap().into_wire();
    assert_eq!(current["engine_version"], "2.10.0");
    for field in [
        "lognormal_interval_contract",
        "numerical_contract",
        "retransformation_contract",
        "inference_contract",
    ] {
        let mut damaged = current.clone();
        damaged.as_object_mut().unwrap().remove(field);
        assert!(
            aimob_engine::methods::RecognizedResult::decode(Method::Regression, damaged).is_err(),
            "{field}"
        );
    }
}

#[test]
fn the_public_memory_matches_independent_small_and_large_degree_quantiles() {
    let references: Value = serde_json::from_str(include_str!(
        "../../../test/fixtures/lognormal-interval-independent.json"
    ))
    .unwrap();
    for expected in references["quantiles"].as_array().unwrap() {
        let df = expected["df"].as_u64().unwrap() as usize;
        let n = if df == 1 { 4 } else { df + 2 };
        let mut wire = request("log");
        wire["rows"]=json!((0..n).map(|i|{let x=if i<n/2{-1.0}else{1.0};let z=if i%2==0{-1.0}else{1.0};let residual=if df==1{x*z}else{z};json!({"x":x,"z":z,"y":(100_f64.ln()+0.2*x+0.3*(if df==1{z}else{0.0})+(df as f64*4_f64.ln()/n as f64).sqrt()*residual).exp()})}).collect::<Vec<_>>());
        wire["element_ids"] = json!((0..n).map(|i| format!("E{i}")).collect::<Vec<_>>());
        if df == 1 {
            wire["independent_variables"] = json!(["x", "z"]);
            wire["projections"][0]["values"]["z"] = json!(0);
        }
        wire["lognormal_interval_contract"] =
            serde_json::to_value(aimob_engine::linear::lognormal_interval::contract()).unwrap();
        let result =
            Command::decode(Method::Regression, wire).unwrap().execute().unwrap().into_wire();
        let actual = &result["projections"][0]["lognormal_mean_interval"]["quantiles"];
        for (key, source) in
            [("student_t_95", "t95"), ("chi_squared_05", "chi05"), ("chi_squared_95", "chi95")]
        {
            let value = actual[key].as_f64().unwrap();
            let reference = expected[source].as_f64().unwrap();
            assert!(
                (value - reference).abs() <= 1e-10 + 1e-10 * reference.abs(),
                "df{df}: {key} {value} vs {reference}"
            );
        }
    }
}

#[test]
fn the_adoption_basis_carries_the_block_even_when_an_individual_prediction_interval_exists() {
    let mut wire = request("log");
    wire["lognormal_interval_contract"] =
        serde_json::to_value(aimob_engine::linear::lognormal_interval::contract()).unwrap();
    let recognized = Command::decode(Method::Regression, wire).unwrap().execute().unwrap();
    // The plug-in mean has no qualified CI, so the adoption basis carries none; the
    // individual prediction interval stays a distinct quantity.
    let basis = recognized.adoption_basis("subject").unwrap();
    assert!(basis.confidence_interval.is_none());
    assert!(basis.prediction_interval.is_some());
    let wire = recognized.into_wire();
    let evidence = &wire["projections"][0]["lognormal_mean_interval"];
    assert_eq!(evidence["eligibility"]["adoption"], false);
}

#[test]
fn a_representable_point_keeps_a_specific_unavailable_reason_for_an_unrepresentable_interval() {
    let mut wire = request("log");
    wire["projections"][0]["values"]["x"] = json!(1200);
    wire["lognormal_interval_contract"] =
        serde_json::to_value(aimob_engine::linear::lognormal_interval::contract()).unwrap();
    let result = Command::decode(Method::Regression, wire).unwrap().execute().unwrap().into_wire();
    let p = &result["projections"][0];
    let leaf = &p["lognormal_mean_interval"];
    assert!(p["point_estimate"].as_f64().unwrap().is_finite());
    assert_eq!(leaf["mathematical_status"], "unavailable");
    assert!(leaf["bounds"].is_null());
    assert!(leaf["unavailable_reason"].as_str().unwrap().contains("overflow/underflow"));
    assert!(leaf["quantiles"].is_object());
    assert!(leaf["eta_interval"].is_object());
}

#[test]
fn log10_and_positive_monetary_rescaling_preserve_the_mean_target_and_region() {
    let execute = |mut wire: Value| {
        wire["lognormal_interval_contract"] =
            serde_json::to_value(aimob_engine::linear::lognormal_interval::contract()).unwrap();
        Command::decode(Method::Regression, wire).unwrap().execute().unwrap().into_wire()
    };
    let natural = execute(request("log"));
    let decimal = execute(request("log10"));
    let mut scaled = request("log");
    for row in scaled["rows"].as_array_mut().unwrap() {
        row["y"] = json!(row["y"].as_f64().unwrap() * 10.);
    }
    let scaled = execute(scaled);
    {
        let field = "point_estimate";
        let value = natural["projections"][0][field].as_f64().unwrap();
        assert!(
            (decimal["projections"][0][field].as_f64().unwrap() - value).abs()
                < 1e-8 + 1e-9 * value
        );
        assert!(
            (scaled["projections"][0][field].as_f64().unwrap() - 10. * value).abs()
                < 1e-8 + 1e-9 * 10. * value
        );
    }
    for bound in ["low", "high"] {
        let value =
            natural["projections"][0]["lognormal_mean_interval"]["bounds"][bound].as_f64().unwrap();
        assert!(
            (decimal["projections"][0]["lognormal_mean_interval"]["bounds"][bound]
                .as_f64()
                .unwrap()
                - value)
                .abs()
                < 1e-8 + 1e-9 * value
        );
        assert!(
            (scaled["projections"][0]["lognormal_mean_interval"]["bounds"][bound]
                .as_f64()
                .unwrap()
                - 10. * value)
                .abs()
                < 1e-8 + 1e-9 * 10. * value
        );
    }
}

#[test]
fn unsupported_levels_and_zero_variance_keep_specific_reasons_and_a_finite_point() {
    let mut ninety = request("log");
    ninety["confidence_level"] = json!(0.9);
    ninety["lognormal_interval_contract"] =
        serde_json::to_value(aimob_engine::linear::lognormal_interval::contract()).unwrap();
    let result =
        Command::decode(Method::Regression, ninety).unwrap().execute().unwrap().into_wire();
    assert_eq!(
        result["projections"][0]["lognormal_mean_interval"]["mathematical_status"],
        "unavailable"
    );
    assert!(
        result["projections"][0]["lognormal_mean_interval"]["unavailable_reason"]
            .as_str()
            .unwrap()
            .contains("somente")
    );
    let mut perfect = request("log");
    for row in perfect["rows"].as_array_mut().unwrap() {
        row["y"] = json!((100_f64.ln() + 0.2 * row["x"].as_f64().unwrap()).exp());
    }
    perfect["lognormal_interval_contract"] =
        serde_json::to_value(aimob_engine::linear::lognormal_interval::contract()).unwrap();
    let result =
        Command::decode(Method::Regression, perfect).unwrap().execute().unwrap().into_wire();
    assert!(result["projections"][0]["point_estimate"].as_f64().unwrap().is_finite());
    assert!(result["projections"][0]["lognormal_mean_interval"]["bounds"].is_null());
    assert!(
        result["projections"][0]["lognormal_mean_interval"]["unavailable_reason"]
            .as_str()
            .unwrap()
            .contains("degenerados")
    );
}

#[test]
fn a_prior_declaration_does_not_qualify_even_a_narrow_region_and_same_sample_origin_stays_blocked()
{
    for kind in ["unknown", "pre_specified", "same_sample_material_choice"] {
        let mut wire = request("log");
        let x = [-1., -1., -1., -1., 1., 1., 1., 1.];
        let r = [-1., -1., 1., 1., -1., -1., 1., 1.];
        wire["rows"] = json!(
            x.iter()
                .zip(r)
                .map(
                    |(x, r)| json!({"x":x,"y":(100_f64.ln()+0.2*x+(3.*0.01_f64/4.).sqrt()*r).exp()})
                )
                .collect::<Vec<_>>()
        );
        let declaration = match kind {
            "pre_specified" => {
                json!({"kind":kind,"justification":"Modelo declarado antes da estimação conforme projeto registrado.","sourceReference":"Projeto da avaliação anterior à amostra."})
            }
            "same_sample_material_choice" => {
                json!({"kind":kind,"justification":"Modelo escolhido depois de examinar esta amostra.","criteria":["Busca na mesma amostra"]})
            }
            _ => json!({"kind":kind}),
        };
        let request: aimob_engine::RegressionRequest =
            serde_json::from_value(wire.clone()).unwrap();
        wire["selection_provenance"] = serde_json::to_value(
            aimob_engine::linear::inference_scope::provenance(
                &request,
                serde_json::from_value(declaration).unwrap(),
                kind == "same_sample_material_choice",
            )
            .unwrap(),
        )
        .unwrap();
        wire["lognormal_interval_contract"] =
            serde_json::to_value(aimob_engine::linear::lognormal_interval::contract()).unwrap();
        let result =
            Command::decode(Method::Regression, wire).unwrap().execute().unwrap().into_wire();
        let p = &result["projections"][0];
        let leaf = &p["lognormal_mean_interval"];
        assert!(
            leaf["bounds"]["high"].as_f64().unwrap() - leaf["bounds"]["low"].as_f64().unwrap()
                < 0.3 * p["point_estimate"].as_f64().unwrap()
        );
        assert_eq!(leaf["eligibility"]["precision"], false);
        assert_eq!(leaf["eligibility"]["adoption"], false);
        assert_eq!(p["precision_state"], "unavailable");
        assert!(p["confidence_interval"].is_null());
    }
}
