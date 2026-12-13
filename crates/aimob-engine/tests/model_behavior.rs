//! Comportamento do modelo (#724): função estimativa na escala de Y, elasticidade pontual por
//! avaliando e curva de resposta, conferidos no exemplo de terreno de referência.

use aimob_engine::RegressionRequest;
use aimob_engine::linear::behavior::{CURVE_POINTS, response_curve};
use aimob_engine::linear::models::NamedProjection;
use aimob_engine::linear::regression::fit_linear_regression;
use aimob_engine::linear::{least_squares, retransformation as rt};
use serde_json::{Value, json};
use std::collections::BTreeMap;

const FIXTURE: &str = include_str!("../../../test/fixtures/terreno-referencia.json");

fn request_with(subjects: Vec<Value>) -> RegressionRequest {
    let fixture: Value = serde_json::from_str(FIXTURE).unwrap();
    let document = &fixture["document"];
    let definitions: Vec<Value> = document["variables"].as_array().unwrap().clone();
    serde_json::from_value(json!({
        "rows": document["sample"].as_array().unwrap().iter().map(|r| r["values"].clone()).collect::<Vec<_>>(),
        "dependent_variable": document["dependent"]["key"],
        "dependent_transformation": document["dependentTransformation"],
        "independent_variables": document["independentVariables"],
        "transformations": document["transformations"],
        "confidence_level": document["confidenceLevel"],
        "projection": subjects.first().map(|s| s["values"].clone()),
        "projections": subjects,
        "variable_definitions": definitions,
        "dependent_variable_definition": document["dependent"],
    }))
    .unwrap()
}

fn subject(id: &str, designation: &str, area: f64) -> Value {
    json!({"subject_property_id": id, "designation": designation,
        "values": {"area_terreno": area, "vocacao": 2.0, "benfeitorias": 2.0, "localizacao": 2.0}})
}

fn terreno_referencia() -> RegressionRequest {
    request_with(vec![subject("centro", "Terreno avaliando (Centro)", 471.79)])
}

fn wire(request: &RegressionRequest) -> Value {
    serde_json::to_value(fit_linear_regression(request).unwrap()).unwrap()
}

fn close(actual: f64, expected: f64, tolerance: f64, what: &str) {
    assert!((actual - expected).abs() <= tolerance, "{what}: {actual} × {expected}");
}

#[test]
fn elasticidade_da_area_no_avaliando_e_2b_sobre_y_transformado() {
    let result = wire(&terreno_referencia());
    let point = &result["model_behavior"]["elasticity"]["points"][0];
    assert_eq!(point["point_kind"], "subject");
    assert_eq!(point["subject_property_id"], "centro");
    assert_eq!(point["values"]["area_terreno"], 471.79);
    let elasticity = point["elasticities"]["area_terreno"]["value"].as_f64().unwrap();
    // Y = z², z = ŷ na escala √; ∂Y/∂ln(A) = 2·z·b ⇒ e = 2·b/z.
    let b = result["coefficient_statistics"]["area_terreno"]["estimate"].as_f64().unwrap();
    let z = result["projections"][0]["point_estimate_transformed"].as_f64().unwrap();
    close(z, 1734.4976, 5e-5, "ŷ na escala √");
    close(elasticity, 2.0 * b / z, 1e-6, "elasticidade analítica");
    close(elasticity, 1.0718, 5e-5, "elasticidade da área");
    assert_eq!(result["model_behavior"]["elasticity"]["formula"], "∂Y/∂X · X/Y");
    // O campo legado continua a ler o avaliando principal.
    close(result["elasticities"]["area_terreno"].as_f64().unwrap(), elasticity, 1e-8, "legado");
}

#[test]
fn elasticidade_e_calculada_em_cada_avaliando_no_seu_ponto() {
    let request =
        request_with(vec![subject("a", "Pequeno", 300.0), subject("b", "Grande", 1200.0)]);
    let result = wire(&request);
    let points = result["model_behavior"]["elasticity"]["points"].as_array().unwrap();
    assert_eq!(points.len(), 2);
    let area =
        |index: usize| points[index]["elasticities"]["area_terreno"]["value"].as_f64().unwrap();
    assert_eq!(points[0]["values"]["area_terreno"], 300.0);
    assert_eq!(points[1]["values"]["area_terreno"], 1200.0);
    assert!((area(0) - area(1)).abs() > 1e-3, "pontos diferentes, elasticidades diferentes");
    for (index, projection) in result["projections"].as_array().unwrap().iter().enumerate() {
        let b = result["coefficient_statistics"]["area_terreno"]["estimate"].as_f64().unwrap();
        let z = projection["point_estimate_transformed"].as_f64().unwrap();
        close(area(index), 2.0 * b / z, 1e-6, "elasticidade por avaliando");
        assert_eq!(points[index]["estimate"], projection["point_estimate"]);
    }
}

#[test]
fn sem_avaliando_a_elasticidade_e_lida_na_media_das_regressoras() {
    let mut request = terreno_referencia();
    request.projection = None;
    request.projections.clear();
    let result = wire(&request);
    let point = &result["model_behavior"]["elasticity"]["points"][0];
    assert_eq!(point["point_kind"], "sample_mean");
    let mean = result["descriptive_statistics"]["area_terreno"]["mean"].as_f64().unwrap();
    close(point["values"]["area_terreno"].as_f64().unwrap(), mean, 1e-6, "média da área");
}

#[test]
fn dicotomica_e_ponto_fora_do_dominio_ficam_indisponiveis_com_motivo() {
    let mut request = terreno_referencia();
    for definition in &mut request.variable_definitions {
        if definition["key"] == "benfeitorias" {
            definition["representation"] = json!("dichotomous");
        }
    }
    let result = wire(&request);
    let reading =
        &result["model_behavior"]["elasticity"]["points"][0]["elasticities"]["benfeitorias"];
    assert!(reading["value"].is_null());
    assert!(reading["unavailable_reason"].as_str().unwrap().contains("dicotômica"));
    assert!(result["elasticities"]["benfeitorias"].is_null());
}

#[test]
fn funcao_estimativa_na_escala_de_y_do_terreno_referencia() {
    let result = wire(&terreno_referencia());
    let function = &result["model_behavior"]["estimating_function"];
    assert_eq!(
        function["dependent_scale"],
        "Valor total = (−4187,9745 + 929,55890·ln(Área Terreno) − 326,03768/Vocação + 72,397396·Benfeitorias + 54,458797·Localização²)²"
    );
    assert_eq!(
        function["transformed_scale"],
        "√(Valor total) = −4187,9745 + 929,55890·ln(Área Terreno) − 326,03768/Vocação + 72,397396·Benfeitorias + 54,458797·Localização²"
    );
}

#[test]
fn funcao_estimativa_aplica_a_inversa_de_cada_transformacao_de_y() {
    let expected = [
        ("identity", "Valor total = "),
        ("log", "Valor total = exp("),
        ("log10", "Valor total = 10^("),
        ("inverse", "Valor total = 1/("),
        ("square", "Valor total = √("),
        ("sqrt", "Valor total = ("),
        ("inverse_square", "Valor total = 1/√("),
        ("inverse_sqrt", "Valor total = 1/("),
    ];
    for (kind, prefix) in expected {
        let mut request = synthetic();
        request.dependent_transformation = kind.into();
        let result = wire(&request);
        let text = result["model_behavior"]["estimating_function"]["dependent_scale"]
            .as_str()
            .unwrap()
            .to_string();
        assert!(text.starts_with(prefix), "{kind}: {text}");
        // A função escrita reproduz a estimativa do avaliando na escala de Y.
        let estimate = result["projections"][0]["point_estimate"].as_f64().unwrap();
        let function = &result["model_behavior"]["estimating_function"]["transformed_scale"];
        let replayed = replay(&request, function.as_str().unwrap(), kind);
        close(replayed, estimate, estimate.abs() * 1e-5, kind);
    }
    let mut request = terreno_referencia();
    request.transformations = BTreeMap::from([
        ("area_terreno".into(), "log10".into()),
        ("vocacao".into(), "sqrt".into()),
        ("benfeitorias".into(), "identity".into()),
        ("localizacao".into(), "square".into()),
    ]);
    let text = wire(&request)["model_behavior"]["estimating_function"]["dependent_scale"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(text.contains("·log(Área Terreno)") && text.contains("·√(Vocação)"), "{text}");
}

#[test]
fn inversas_compostas_escrevem_a_equacao_e_a_elasticidade_que_a_derivada_confirma() {
    for kind in ["identity", "inverse_square", "inverse_sqrt", "square", "sqrt", "log"] {
        let mut request = synthetic();
        request.dependent_transformation = kind.into();
        request.transformations = BTreeMap::from([
            ("area".into(), "inverse_square".into()),
            ("frente".into(), "inverse_sqrt".into()),
        ]);
        let result = wire(&request);
        let function = result["model_behavior"]["estimating_function"]["transformed_scale"]
            .as_str()
            .unwrap()
            .to_string();
        assert!(function.contains("/(Área Terreno)²"), "{function}");
        assert!(function.contains("/√(Frente)"), "{function}");
        let estimate = result["projections"][0]["point_estimate"].as_f64().unwrap();
        close(replay(&request, &function, kind), estimate, estimate.abs() * 1e-5, kind);
        // Elasticidade pontual conferida por diferença central sobre a equação escrita.
        let point = &result["model_behavior"]["elasticity"]["points"][0];
        for var in ["area", "frente"] {
            let reported = point["elasticities"][var]["value"].as_f64().unwrap();
            let step = 1e-5;
            let mut up = request.clone();
            let mut down = request.clone();
            let x = request.projections[0].values[var];
            up.projections[0].values.insert(var.into(), x * (1.0 + step));
            down.projections[0].values.insert(var.into(), x * (1.0 - step));
            let numeric = (replay(&up, &function, kind) - replay(&down, &function, kind))
                / (2.0 * step * replay(&request, &function, kind));
            close(reported, numeric, 1e-4 * numeric.abs().max(1e-3), &format!("{kind}/{var}"));
        }
    }
}

/// Amostra positiva em que todas as transformações de Y são admissíveis.
fn synthetic() -> RegressionRequest {
    let rows: Vec<Value> = (1..=12)
        .map(|i| {
            let area = 100.0 + 25.0 * i as f64;
            let front = 8.0 + (i % 5) as f64;
            let wobble = [3.0, -2.0, 1.5, -1.0][i % 4];
            json!({"area": area, "frente": front, "valor_total": 400.0 + 1.8 * area + 12.0 * front + wobble})
        })
        .collect();
    serde_json::from_value(json!({
        "rows": rows,
        "dependent_variable": "valor_total",
        "independent_variables": ["area", "frente"],
        "transformations": {"area": "log", "frente": "inverse"},
        "projections": [{"designation": "A", "values": {"area": 260.0, "frente": 10.0}}],
        "variable_definitions": [{"key": "area", "label": "Área Terreno"}, {"key": "frente", "label": "Frente"}],
        "dependent_variable_definition": {"key": "valor_total", "label": "Valor total"},
    }))
    .unwrap()
}

/// Coeficientes lidos do texto da equação, na ordem: intercepto e regressoras.
fn written_coefficients(function: &str) -> Vec<f64> {
    let rhs = function.split(" = ").nth(1).unwrap();
    let marked = rhs.replace(" + ", "\u{1}+").replace(" − ", "\u{1}−");
    marked
        .split('\u{1}')
        .map(|part| {
            let (sign, body) = match part.chars().next() {
                Some('+') => (1.0, &part[1..]),
                Some('−') => (-1.0, &part['−'.len_utf8()..]),
                _ => (1.0, part),
            };
            let number: String =
                body.chars().take_while(|c| c.is_ascii_digit() || *c == ',').collect();
            sign * number.replace(',', ".").parse::<f64>().unwrap()
        })
        .collect()
}

/// Reavalia a equação escrita, como faria o leitor do laudo.
fn replay(request: &RegressionRequest, function: &str, kind: &str) -> f64 {
    let values = &request.projections[0].values;
    let coefficients = written_coefficients(function);
    assert_eq!(coefficients.len(), request.independent_variables.len() + 1, "{function}");
    let mut z = coefficients[0];
    for (index, var) in request.independent_variables.iter().enumerate() {
        let x = values[var];
        let g = match request.transformations[var].as_str() {
            "log" => x.ln(),
            "inverse" => 1.0 / x,
            "square" => x * x,
            "sqrt" => x.sqrt(),
            "inverse_square" => 1.0 / (x * x),
            "inverse_sqrt" => 1.0 / x.sqrt(),
            _ => x,
        };
        z += coefficients[index + 1] * g;
    }
    match kind {
        "log" => z.exp(),
        "log10" => 10f64.powf(z),
        "inverse" => 1.0 / z,
        "square" => z.sqrt(),
        "sqrt" => z * z,
        "inverse_square" => 1.0 / z.sqrt(),
        "inverse_sqrt" => 1.0 / (z * z),
        _ => z,
    }
}

fn named(request: &RegressionRequest) -> NamedProjection {
    request.projections[0].clone()
}

#[test]
fn curva_coincide_com_a_projecao_no_ponto_do_avaliando() {
    let request = terreno_referencia();
    let result = wire(&request);
    let curve = response_curve(&request, &named(&request), "area_terreno").unwrap();
    let points = curve["points"].as_array().unwrap();
    assert!(points.len() > CURVE_POINTS, "15 pontos da faixa mais o avaliando");
    let at_subject: Vec<_> = points.iter().filter(|p| p["is_subject"] == true).collect();
    assert_eq!(at_subject.len(), 1);
    let projection = &result["projections"][0];
    assert_eq!(at_subject[0]["estimate"], projection["point_estimate"]);
    assert_eq!(at_subject[0]["confidence_interval"], projection["confidence_interval"]);
    close(at_subject[0]["estimate"].as_f64().unwrap(), 3_008_481.90, 0.01, "estimativa");
    close(
        at_subject[0]["confidence_interval"]["low"].as_f64().unwrap(),
        2_776_802.51,
        0.01,
        "IC80 inf.",
    );
    close(
        at_subject[0]["confidence_interval"]["high"].as_f64().unwrap(),
        3_249_442.93,
        0.01,
        "IC80 sup.",
    );
    // Faixa amostral igualmente espaçada, crescente com a área neste modelo.
    let range = &curve["sample_range"];
    let grid: Vec<f64> = points
        .iter()
        .filter(|p| p["is_subject"] == false)
        .map(|p| p["value"].as_f64().unwrap())
        .collect();
    assert_eq!(grid.len(), CURVE_POINTS);
    close(grid[0], range["minimum"].as_f64().unwrap(), 1e-8, "mínimo");
    close(grid[CURVE_POINTS - 1], range["maximum"].as_f64().unwrap(), 1e-8, "máximo");
    let step = grid[1] - grid[0];
    assert!(grid.windows(2).all(|w| ((w[1] - w[0]) - step).abs() < 1e-6));
    let estimates: Vec<f64> = points.iter().map(|p| p["estimate"].as_f64().unwrap()).collect();
    assert!(estimates.windows(2).all(|w| w[1] > w[0]));
    assert_eq!(curve["excluded"], json!([]));
}

#[test]
fn variavel_de_codigo_percorre_so_os_codigos_da_amostra() {
    let request = terreno_referencia();
    let curve = response_curve(&request, &named(&request), "localizacao").unwrap();
    assert_eq!(curve["discrete"], true);
    let fixture: Value = serde_json::from_str(FIXTURE).unwrap();
    let mut codes: Vec<f64> = fixture["document"]["sample"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["values"]["localizacao"].as_f64().unwrap())
        .collect();
    codes.sort_by(f64::total_cmp);
    codes.dedup();
    let values: Vec<f64> =
        curve["points"].as_array().unwrap().iter().map(|p| p["value"].as_f64().unwrap()).collect();
    assert_eq!(values, codes);
}

#[test]
fn avaliando_fora_da_faixa_e_marcado_como_extrapolacao() {
    let mut request = terreno_referencia();
    request.projections[0].values.insert("area_terreno".into(), 100_000.0);
    let curve = response_curve(&request, &named(&request), "area_terreno").unwrap();
    let points = curve["points"].as_array().unwrap();
    let subject = points.iter().find(|p| p["is_subject"] == true).unwrap();
    assert_eq!(subject["extrapolation"], true);
    assert_eq!(subject["extrapolated_variables"], json!(["area_terreno"]));
    assert!(
        points.iter().filter(|p| p["is_subject"] == false).all(|p| p["extrapolation"] == false)
    );
}

#[test]
fn pontos_fora_do_dominio_da_transformacao_ficam_fora_com_o_motivo() {
    // Regressora inversa com amostra dos dois lados do zero: o zero da grade não existe em 1/X.
    let rows: Vec<BTreeMap<String, f64>> = [-2.0, -1.0, 1.0, 2.0, 3.0, 4.0, -1.5, 5.0]
        .iter()
        .enumerate()
        .map(|(i, x)| {
            BTreeMap::from([("x".into(), *x), ("y".into(), 10.0 + 2.0 / x + (i as f64) * 0.1)])
        })
        .collect();
    let request: RegressionRequest = serde_json::from_value(json!({
        "rows": rows,
        "dependent_variable": "y",
        "independent_variables": ["x"],
        "transformations": {"x": "inverse"},
        "projections": [{"designation": "A", "values": {"x": 2.0}}],
    }))
    .unwrap();
    let curve = response_curve(&request, &named(&request), "x").unwrap();
    let excluded = curve["excluded"].as_array().unwrap();
    assert_eq!(excluded.len(), 1);
    assert_eq!(excluded[0]["value"], 0.0);
    assert!(excluded[0]["reason"].as_str().unwrap().contains("zero"));
}

#[test]
fn curva_recusa_variavel_que_nao_e_regressora() {
    let request = terreno_referencia();
    assert!(response_curve(&request, &named(&request), "valor_total").is_err());
}

/// Amostra sintética com dispersão multiplicativa, sob o contrato e o estimador informados.
fn retransformed(kind: &str, reference: rt::Contract, method: &str) -> RegressionRequest {
    let mut request = synthetic();
    for (index, row) in request.rows.iter_mut().enumerate() {
        *row.get_mut("valor_total").unwrap() *= [1.3, 0.75, 1.15, 0.85][index % 4];
    }
    request.dependent_transformation = kind.into();
    request.numerical_contract = Some(least_squares::numerical_contract());
    request.retransformation_contract = Some(reference);
    request.retransformation_method = method.into();
    if method == "lognormal_mean" {
        request.retransformation_assumptions = Some(
            serde_json::from_value(json!({
                "normalErrorJustification": "Normalidade condicional assumida no exemplo sintético do teste.",
                "constantVarianceJustification": "Variância constante assumida no exemplo sintético do teste.",
            }))
            .unwrap(),
        );
    }
    request
}

/// Variância residual s² = SSE/(n − p) publicada pela regressão.
fn residual_variance(result: &Value) -> f64 {
    result["fit_statistics"]["residual_standard_error"].as_f64().unwrap().powi(2)
}

/// s² lido da equação na escala de Y: o número que precede `/2)`.
fn variance_written(text: &str) -> f64 {
    let head = text.rsplit_once("/2)").unwrap_or_else(|| panic!("sem s²/2: {text}")).0;
    let mut digits: Vec<char> =
        head.chars().rev().take_while(|c| c.is_ascii_digit() || *c == ',').collect();
    digits.reverse();
    digits.into_iter().collect::<String>().replace(',', ".").parse().unwrap()
}

#[test]
fn media_lognormal_escreve_o_termo_da_variancia_na_equacao_da_escala_de_y() {
    for (kind, opening) in [("log", "Valor total = exp("), ("log10", "Valor total = 10^(")] {
        let request = retransformed(kind, rt::contract(), "lognormal_mean");
        let result = wire(&request);
        let function = &result["model_behavior"]["estimating_function"];
        let text = function["dependent_scale"].as_str().unwrap();
        assert!(text.starts_with(opening), "{kind}: {text}");
        let s2 = residual_variance(&result);
        close(variance_written(text), s2, s2 * 1e-6, kind);
        // Quem refaz a conta pela equação chega à estimativa publicada, e não a exp(μ̂).
        let a = if kind == "log10" { std::f64::consts::LN_10 } else { 1.0 };
        let factor = (a * a * s2 / 2.0).exp();
        assert!(factor > 1.01, "{kind}: fator lognormal {factor}");
        let simple = replay(&request, function["transformed_scale"].as_str().unwrap(), kind);
        let estimate = result["projections"][0]["point_estimate"].as_f64().unwrap();
        close(simple * factor, estimate, estimate.abs() * 1e-5, kind);
    }
}

#[test]
fn media_lognormal_publica_no_comportamento_a_mesma_estimativa_da_projecao() {
    for kind in ["log", "log10"] {
        let result = wire(&retransformed(kind, rt::contract(), "lognormal_mean"));
        let estimate = result["projections"][0]["point_estimate"].as_f64().unwrap();
        let point = &result["model_behavior"]["elasticity"]["points"][0];
        close(point["estimate"].as_f64().unwrap(), estimate, estimate.abs() * 1e-12, kind);
    }
}

#[test]
fn media_lognormal_nao_muda_as_elasticidades_da_inversa_simples() {
    let reading = |result: &Value, var: &str| {
        result["model_behavior"]["elasticity"]["points"][0]["elasticities"][var]["value"]
            .as_f64()
            .unwrap()
    };
    for kind in ["log", "log10"] {
        let mean = wire(&retransformed(kind, rt::contract(), "lognormal_mean"));
        let inverse = wire(&retransformed(kind, rt::contract(), "inverse_function"));
        for var in ["area", "frente"] {
            let expected = reading(&inverse, var);
            close(reading(&mean, var), expected, expected.abs() * 1e-9, &format!("{kind}/{var}"));
        }
    }
}

#[test]
fn media_lognormal_sob_o_contrato_1_0_0_mantem_a_secao_anterior() {
    let result = wire(&retransformed("log", rt::historical_contract(), "lognormal_mean"));
    let text = result["model_behavior"]["estimating_function"]["dependent_scale"].as_str().unwrap();
    assert!(!text.contains("/2"), "{text}");
    let estimate = result["projections"][0]["point_estimate"].as_f64().unwrap();
    let published =
        result["model_behavior"]["elasticity"]["points"][0]["estimate"].as_f64().unwrap();
    assert!(published < estimate / 1.01, "1.0.0 publica exp(μ̂): {published} × {estimate}");
}
