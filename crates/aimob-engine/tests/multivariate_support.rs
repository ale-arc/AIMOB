//! Suporte multivariado do avaliando (#676): resultados públicos do motor contra oráculos
//! independentes (fórmula fechada da alavancagem, desigualdades e distâncias geométricas).

use aimob_engine::linear::{RegressionRequest, regression::fit_linear_regression, support};
use serde_json::{Value, json};

fn quantitative(key: &str) -> Value {
    json!({"key":key,"label":key,"unit":"u","representation":"quantitative"})
}

fn request(
    rows: Vec<Value>,
    keys: &[&str],
    definitions: Vec<Value>,
    subjects: Vec<Value>,
) -> RegressionRequest {
    let ids: Vec<String> = (1..=rows.len()).map(|i| format!("e{i:02}")).collect();
    let projections: Vec<Value> = subjects
        .iter()
        .enumerate()
        .map(|(i, values)| json!({"subject_property_id":format!("s{i}"),"designation":format!("Avaliando {i}"),"values":values}))
        .collect();
    serde_json::from_value(json!({
        "rows": rows, "element_ids": ids, "dependent_variable": "y",
        "independent_variables": keys, "variable_definitions": definitions,
        "projections": projections,
        "support_contract": support::contract(),
    }))
    .unwrap()
}

fn supports(request: &RegressionRequest) -> Vec<Value> {
    fit_linear_regression(request)
        .unwrap()
        .projections
        .into_iter()
        .map(|p| p["support"].clone())
        .collect()
}

fn close(actual: &Value, expected: f64, what: &str) {
    let actual = actual.as_f64().unwrap_or_else(|| panic!("{what} ausente: {actual}"));
    assert!((actual - expected).abs() <= 1e-7, "{what}: {actual} × {expected}");
}

/// Média e desvio-padrão amostral, calculados aqui, fora do motor.
fn standardizer(column: &[f64]) -> impl Fn(f64) -> f64 {
    let n = column.len() as f64;
    let mean = column.iter().sum::<f64>() / n;
    let sd = (column.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / (n - 1.0)).sqrt();
    move |v| (v - mean) / sd
}

#[test]
fn alavancagem_do_ponto_novo_segue_a_formula_fechada_sem_truncar() {
    let xs = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0];
    let rows = xs.iter().map(|x| json!({"x":x,"y":3.0 + 2.0 * x + (x * 7.0f64).sin()})).collect();
    let subjects = vec![json!({"x":3.5}), json!({"x":6.0}), json!({"x":30.0})];
    let support = supports(&request(rows, &["x"], vec![quantitative("x")], subjects));
    let (n, mean) = (6.0, 3.5);
    let sxx: f64 = xs.iter().map(|x| (x - mean) * (x - mean)).sum();
    let oracle = |x0: f64| 1.0 / n + (x0 - mean).powi(2) / sxx;
    for (block, x0) in support.iter().zip([3.5, 6.0, 30.0]) {
        let leverage = &block["leverage"];
        assert_eq!(leverage["status"], "computed");
        close(&leverage["value"], oracle(x0), "h0");
        close(&leverage["mean_leverage"], 2.0 / 6.0, "p/n");
        close(&leverage["reference"], 4.0 / 6.0, "2p/n");
        assert_eq!(leverage["comparison"], "greater_than");
        assert_eq!(leverage["parameter_count"], 2);
        assert_eq!(leverage["observation_count"], 6);
        assert_eq!(leverage["quantity"], "new_point_leverage");
        assert_eq!(leverage["policy"]["policy_id"], "support-screening-policy");
        assert_eq!(leverage["policy"]["policy_hash"].as_str().map(str::len), Some(64));
    }
    assert_eq!(support[0]["leverage"]["above_reference"], false);
    // Extremo observado: 1/6 + 6,25/17,5 = 0,5238 < 0,6667.
    assert_eq!(support[1]["leverage"]["above_reference"], false);
    let far = &support[2]["leverage"];
    assert!(oracle(30.0) > 1.0);
    assert_eq!(far["exceeds_one"], true);
    assert_eq!(far["above_reference"], true);
    let text = serde_json::to_string(&support).unwrap().to_lowercase();
    assert!(!text.contains("risco alto") && !text.contains("reprovado"));
}

fn triangle_rows() -> Vec<Value> {
    [(0.0, 0.0), (2.0, 0.0), (0.0, 2.0), (0.5, 0.5), (0.4, 0.3), (0.3, 0.6), (1.0, 0.2)]
        .iter()
        .map(|(a, b)| json!({"a":a,"b":b,"y":10.0 + 3.0 * a + 2.0 * b + (a * 5.0f64 + b).sin()}))
        .collect()
}

#[test]
fn triangulo_identifica_fora_do_suporte_conjunto_dentro_das_faixas() {
    let subjects =
        vec![json!({"a":0.5,"b":0.5}), json!({"a":1.0,"b":1.0}), json!({"a":1.5,"b":1.5})];
    let request =
        request(triangle_rows(), &["a", "b"], vec![quantitative("a"), quantitative("b")], subjects);
    let result = fit_linear_regression(&request).unwrap();
    let support: Vec<_> = result.projections.iter().map(|p| &p["support"]).collect();
    let states: Vec<_> = support.iter().map(|s| s["hull"]["membership"].clone()).collect();
    assert_eq!(states, [json!("interior"), json!("boundary"), json!("exterior")]);
    // Faixas individuais e extrapolação normativa continuam dizendo "dentro".
    let exterior = &result.projections[2];
    assert!(
        exterior["extrapolations"].as_array().unwrap().iter().all(|e| e["extrapolated"] == false)
    );
    assert!(
        support[2]["ranges"]["variables"].as_array().unwrap().iter().all(|v| v["inside"] == true)
    );
    assert_eq!(support[1]["hull"]["margin"], 0.0);

    // Oráculo: padronização própria e distância ponto-segmento à hipotenusa (2,0)-(0,2).
    let rows = triangle_rows();
    let column = |k: &str| rows.iter().map(|r| r[k].as_f64().unwrap()).collect::<Vec<_>>();
    let (ca, cb) = (column("a"), column("b"));
    let (za, zb) = (standardizer(&ca), standardizer(&cb));
    let p = [za(1.5), zb(1.5)];
    let (u, v) = ([za(2.0), zb(0.0)], [za(0.0), zb(2.0)]);
    let e = [v[0] - u[0], v[1] - u[1]];
    let t = (((p[0] - u[0]) * e[0] + (p[1] - u[1]) * e[1]) / (e[0] * e[0] + e[1] * e[1]))
        .clamp(0.0, 1.0);
    let gap = ((p[0] - u[0] - t * e[0]).powi(2) + (p[1] - u[1] - t * e[1]).powi(2)).sqrt();
    close(&support[2]["hull"]["margin"], -gap, "margem exterior");
    assert!(support[0]["hull"]["margin"].as_f64().unwrap() > 0.0);
    close(&support[0]["standardization"]["subject"]["a"], za(0.5), "z do avaliando");
    assert_eq!(support[0]["hull"]["partial_scope"], false);
    assert_eq!(support[0]["hull"]["plot"]["points"].as_array().unwrap().len(), 7);
    assert_eq!(support[0]["neighbors"]["available"], 5);
    assert_eq!(support[0]["stratum"]["kind"], "active_sample");
    assert_eq!(support[0]["coverage"]["status"], "not_applicable");
}

#[test]
fn tetraedro_exterior_em_tres_dimensoes_sem_projecao_plana() {
    let points = [
        (0.0, 0.0, 0.0),
        (1.0, 0.0, 0.0),
        (0.0, 1.0, 0.0),
        (0.0, 0.0, 1.0),
        (0.1, 0.1, 0.1),
        (0.2, 0.1, 0.3),
        (0.3, 0.2, 0.1),
    ];
    let rows: Vec<Value> = points
        .iter()
        .map(|(a, b, c)| json!({"a":a,"b":b,"c":c,"y":5.0 + a + 2.0 * b + 3.0 * c + (a * 9.0f64 + b).cos()}))
        .collect();
    let defs = vec![quantitative("a"), quantitative("b"), quantitative("c")];
    let support =
        supports(&request(rows, &["a", "b", "c"], defs, vec![json!({"a":0.6,"b":0.6,"c":0.6})]));
    let hull = &support[0]["hull"];
    assert_eq!(hull["membership"], "exterior");
    assert!(hull["margin"].as_f64().unwrap() < 0.0);
    assert_eq!(hull["dimensions"], json!(["a", "b", "c"]));
    assert!(hull["plot"].is_null(), "3D não publica projeção plana como prova");
}

/// Amostra com quatro regressoras quantitativas, sem dependência linear entre elas.
fn four_dimensional_rows(count: usize) -> Vec<Value> {
    (0..count)
        .map(|i| {
            let i = i as f64;
            json!({"a":i,"b":(i * 1.7).sin(),"c":(i * 0.9).cos(),"d":(i * 2.3).sin() * i,"y":i + (i * 3.1).sin()})
        })
        .collect()
}

fn four_dimensional(rows: Vec<Value>, subjects: Vec<Value>) -> RegressionRequest {
    let keys = ["a", "b", "c", "d"];
    request(rows, &keys, keys.iter().map(|k| quantitative(k)).collect(), subjects)
}

/// Média das linhas, que é combinação convexa da amostra.
fn centroid(rows: &[Value]) -> Value {
    let mean =
        |key: &str| rows.iter().map(|r| r[key].as_f64().unwrap()).sum::<f64>() / rows.len() as f64;
    json!({"a":mean("a"),"b":mean("b"),"c":mean("c"),"d":mean("d")})
}

#[test]
fn acima_de_tres_dimensoes_sai_a_pertenca_sem_margem() {
    let rows = four_dimensional_rows(12);
    let mut vertex = rows[11].clone();
    vertex.as_object_mut().unwrap().remove("y");
    // Cada valor está na sua faixa, mas nenhum elemento com `a` alto tem `b` e `c` altos.
    let outside = json!({"a":11.0,"b":0.9,"c":0.9,"d":0.0});
    let support =
        supports(&four_dimensional(rows.clone(), vec![centroid(&rows), vertex, outside.clone()]));
    let memberships: Vec<_> = support.iter().map(|s| s["hull"]["membership"].clone()).collect();
    assert_eq!(memberships, ["inside", "inside", "outside"]);
    assert!(
        support[2]["ranges"]["variables"].as_array().unwrap().iter().all(|v| v["inside"] == true)
    );
    for block in &support {
        let hull = &block["hull"];
        assert_eq!(block["contract"]["contract_version"], "1.1.0");
        assert_eq!(hull["status"], "computed");
        assert_eq!(hull["method"], "linear_programming");
        assert!(hull["margin"].is_null(), "margem nunca é aproximada");
        assert_eq!(hull["margin_reason_code"], "facet_dimension_limit");
        assert!(hull["margin_reason"].as_str().unwrap().contains("até 3 dimensões"));
        assert_eq!(hull["distinct_point_count"], 12);
        assert!(hull["plot"].is_null());
        assert_eq!(block["neighbors"]["status"], "computed");
        assert_eq!(block["leverage"]["status"], "computed");
    }
}

#[test]
fn permutar_linhas_e_identificadores_nao_muda_a_pertenca() {
    let rows = four_dimensional_rows(30);
    let subjects: Vec<Value> = (0..12)
        .map(|i| {
            let i = f64::from(i);
            json!({"a":4.0 + i * 1.8,"b":(i * 0.8).sin() * 0.7,"c":(i * 1.9).cos() * 0.7,"d":(i * 1.1).sin() * 12.0})
        })
        .collect();
    let memberships = |request: &RegressionRequest| -> Vec<Value> {
        supports(request).iter().map(|s| s["hull"]["membership"].clone()).collect()
    };
    let base = four_dimensional(rows.clone(), subjects.clone());
    let original = memberships(&base);
    assert!(original.contains(&json!("inside")) && original.contains(&json!("outside")));
    let mut permuted = four_dimensional(rows.into_iter().rev().collect(), subjects);
    assert_eq!(memberships(&permuted), original);
    let ids = permuted.element_ids.as_mut().unwrap();
    ids.rotate_left(7);
    assert_eq!(memberships(&permuted), original);
}

#[test]
fn muitos_pontos_trocam_as_facetas_pela_programacao_linear() {
    let rows: Vec<Value> = (0..401)
        .map(|i| {
            let i = f64::from(i);
            let (a, b) = ((i * 0.37).sin() * (i + 1.0), (i * 0.37).cos() * (i + 1.0));
            json!({"a":a,"b":b,"y":500.0 + a + 2.0 * b + (i * 1.3).sin()})
        })
        .collect();
    let defs = vec![quantitative("a"), quantitative("b")];
    let subjects = vec![json!({"a":0.0,"b":0.0}), json!({"a":390.0,"b":390.0})];
    let hulls: Vec<_> = supports(&request(rows, &["a", "b"], defs, subjects))
        .into_iter()
        .map(|s| s["hull"].clone())
        .collect();
    assert_eq!(hulls[0]["membership"], "inside");
    assert_eq!(hulls[1]["membership"], "outside");
    for hull in &hulls {
        assert_eq!(hull["margin_reason_code"], "facet_point_limit");
        assert_eq!(hull["distinct_point_count"], 401);
    }
}

#[test]
fn estrato_degenerado_em_quatro_dimensoes_nunca_sai_como_fora() {
    // No estrato s=1, d = a + b + c; a matriz global do modelo segue regular.
    let rows: Vec<Value> = four_dimensional_rows(24)
        .into_iter()
        .enumerate()
        .map(|(i, mut row)| {
            row["s"] = json!(if i < 12 { 0.0 } else { 1.0 });
            if i >= 12 {
                let sum: f64 = ["a", "b", "c"].iter().map(|k| row[*k].as_f64().unwrap()).sum();
                row["d"] = json!(sum);
            }
            row
        })
        .collect();
    let keys = ["a", "b", "c", "d", "s"];
    let mut defs: Vec<Value> = keys[..4].iter().map(|k| quantitative(k)).collect();
    defs.push(dichotomous("s"));
    let subject = json!({"a":15.0,"b":0.1,"c":0.1,"d":-5.0,"s":1.0});
    let support = supports(&request(rows, &keys, defs, vec![subject]));
    let hull = &support[0]["hull"];
    assert_eq!(hull["status"], "unavailable");
    assert_eq!(hull["reason_code"], "affine_rank");
    assert!(hull.get("membership").is_none());
}

fn dichotomous(key: &str) -> Value {
    json!({"key":key,"label":key,"unit":"","representation":"dichotomous",
        "scale":{"codes":[{"value":0,"meaning":"Sem vaga"},{"value":1,"meaning":"Com vaga"}]}})
}

fn coded(key: &str, codes: &[(f64, &str)]) -> Value {
    json!({"key":key,"label":key,"unit":"","representation":"allocated_code",
        "scale":{"codes":codes.iter().map(|(v, m)| json!({"value":v,"meaning":m})).collect::<Vec<_>>()}})
}

fn mixed_rows(code_of: impl Fn(f64) -> f64) -> Vec<Value> {
    // (d, c): (0,1), (0,2) e (1,2) observados; (1,1) nunca aparece, embora d=1 e c=1 apareçam.
    (0..15)
        .map(|i| {
            let i = i as f64;
            let (d, c) = match i as usize {
                0..5 => (0.0, 1.0),
                5..10 => (0.0, 2.0),
                _ => (1.0, 2.0),
            };
            json!({"x":50.0 + 7.0 * i + (i * 1.3).sin() * 4.0,"z":3.0 + (i * 0.7).cos(),"d":d,"c":code_of(c),
                "y":100.0 + 2.0 * i + 15.0 * d + (i * 2.1).sin()})
        })
        .collect()
}

fn mixed(code_of: impl Fn(f64) -> f64, codes: &[(f64, &str)], subjects: Vec<Value>) -> Vec<Value> {
    supports(&mixed_request(code_of, codes, subjects))
}

fn mixed_request(
    code_of: impl Fn(f64) -> f64,
    codes: &[(f64, &str)],
    subjects: Vec<Value>,
) -> RegressionRequest {
    let defs = vec![quantitative("x"), quantitative("z"), dichotomous("d"), coded("c", codes)];
    request(mixed_rows(code_of), &["x", "z", "d", "c"], defs, subjects)
}

/// Entradas da fixture compartilhada que existem desde o contrato 1.0.0.
fn fixture_requests() -> [RegressionRequest; 2] {
    let codes = [(1.0, "Padrão baixo"), (2.0, "Padrão alto")];
    [
        mixed_request(
            |c| c,
            &codes,
            vec![
                json!({"x":80.0,"z":3.2,"d":1.0,"c":1.0}),
                json!({"x":110.0,"z":3.1,"d":1.0,"c":2.0}),
            ],
        ),
        request(
            triangle_rows(),
            &["a", "b"],
            vec![quantitative("a"), quantitative("b")],
            vec![json!({"a":1.5,"b":1.5})],
        ),
    ]
}

/// Entrada selada antes da 1.1.0: não declarava o contrato de suporte.
fn historical(mut request: RegressionRequest) -> RegressionRequest {
    request.support_contract = None;
    request
}

/// Blocos gravados pelo motor sob `multivariate_support/1.0.0` (commit c7ab8a18). A fixture não se
/// regenera: uma diferença aqui é mudança de semântica de resultado já selado.
#[test]
fn entrada_sob_o_contrato_1_0_0_reproduz_o_bloco_e_o_hash() {
    let recorded: Value = serde_json::from_str(include_str!(
        "../../../test/fixtures/multivariate-support-1.0.0-history.json"
    ))
    .unwrap();
    let reproduced: Vec<Value> =
        fixture_requests().into_iter().flat_map(|request| supports(&historical(request))).collect();
    assert_eq!(recorded["supports"], json!(reproduced));
    assert!(recorded["supports"][2]["support_hash"].as_str().is_some_and(|hash| hash.len() == 64));
}

#[test]
fn contrato_1_0_0_continua_sem_envoltorio_alem_das_facetas() {
    let rows = four_dimensional_rows(12);
    let subject = centroid(&rows);
    let support = supports(&historical(four_dimensional(rows, vec![subject])));
    let hull = &support[0]["hull"];
    assert_eq!(support[0]["contract"]["contract_version"], "1.0.0");
    assert_eq!(hull["status"], "unavailable");
    assert_eq!(hull["reason_code"], "dimension_out_of_contract");
    assert_eq!(
        hull["reason"],
        "4 dimensões numéricas: envoltório fora do contrato inicial (até 3). Faixas, alavancagem e vizinhança permanecem."
    );
    assert!(hull.get("membership").is_none() && hull.get("method").is_none());
}

#[test]
fn contrato_de_suporte_desconhecido_e_recusado() {
    let [mut request, _] = fixture_requests();
    request.support_contract.as_mut().unwrap().sha256 = "a".repeat(64);
    assert!(fit_linear_regression(&request).unwrap_err().contains("Contrato de suporte"));
}

/// Fixture compartilhado com o contrato TypeScript: a forma publicada é conferida nos dois lados.
/// Regerar com `AIMOB_WRITE_FIXTURES=1 cargo test -p aimob-engine --test integration multivariate_support`.
#[test]
fn fixture_do_contrato_corresponde_a_saida_do_motor() {
    let mut produced: Vec<Value> = fixture_requests().iter().flat_map(supports).collect();
    let rows = four_dimensional_rows(12);
    let subject = centroid(&rows);
    produced.extend(supports(&four_dimensional(rows, vec![subject])));
    let produced = json!({"supports": produced});
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test/fixtures/multivariate-support.json");
    if std::env::var_os("AIMOB_WRITE_FIXTURES").is_some() {
        std::fs::write(&path, serde_json::to_string_pretty(&produced).unwrap() + "\n").unwrap();
    }
    let stored: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(stored, produced, "fixture desatualizado: regerar e revisar o contrato TS");
}

#[test]
fn combinacao_nao_observada_esvazia_o_estrato_sem_misturar_combinacoes() {
    let codes = [(1.0, "Padrão baixo"), (2.0, "Padrão alto")];
    let support = mixed(
        |c| c,
        &codes,
        vec![json!({"x":80.0,"z":3.2,"d":1.0,"c":1.0}), json!({"x":110.0,"z":3.1,"d":1.0,"c":2.0})],
    );
    let missing = &support[0];
    let variables = missing["coverage"]["variables"].as_array().unwrap();
    assert!(variables.iter().all(|v| v["subject_state"]["status"] == "observed"));
    assert_eq!(variables[1]["subject_state"]["meaning"], "Padrão baixo");
    assert_eq!(missing["coverage"]["combination"]["count"], 0);
    assert_eq!(missing["coverage"]["combination"]["status"], "not_observed");
    assert_eq!(missing["stratum"]["element_count"], 0);
    for block in ["neighbors", "hull"] {
        assert_eq!(missing[block]["reason_code"], "empty_stratum");
    }
    assert_eq!(missing["leverage"]["status"], "computed");

    let observed = &support[1];
    let stratum: Vec<_> = observed["stratum"]["element_ids"].as_array().unwrap().clone();
    assert_eq!(stratum.len(), 5);
    assert_eq!(observed["coverage"]["observed_combinations"].as_array().unwrap().len(), 3);
    assert_eq!(observed["coverage"]["combination"]["status"], "observed");
    for item in observed["neighbors"]["items"].as_array().unwrap() {
        assert!(stratum.contains(&item["element_id"]), "vizinho fora do estrato");
    }
    assert_eq!(observed["hull"]["dimensions"], json!(["x", "z"]));
    assert_eq!(observed["hull"]["partial_scope"], true);
    let omitted = observed["hull"]["omitted_dimensions"].as_array().unwrap();
    assert_eq!(omitted.len(), 2);
}

#[test]
fn permutar_codigos_preserva_cobertura_e_nao_cria_distancia() {
    let subject = |c: f64| vec![json!({"x":100.0,"z":3.0,"d":1.0,"c":c})];
    let original = mixed(|c| c, &[(1.0, "Padrão baixo"), (2.0, "Padrão alto")], subject(2.0));
    let permuted = mixed(
        |c| if c == 1.0 { 2.0 } else { 1.0 },
        &[(2.0, "Padrão baixo"), (1.0, "Padrão alto")],
        subject(1.0),
    );
    let (a, b) = (&original[0], &permuted[0]);
    let state = |s: &Value| s["coverage"]["variables"][1]["subject_state"].clone();
    assert_eq!(state(a)["meaning"], state(b)["meaning"]);
    assert_eq!(state(a)["count"], state(b)["count"]);
    assert_eq!(a["hull"]["membership"], b["hull"]["membership"]);
    assert_eq!(a["hull"]["margin"], b["hull"]["margin"]);
    assert_eq!(a["neighbors"]["items"][0]["distance"], b["neighbors"]["items"][0]["distance"]);
}

#[test]
fn categoria_desconhecida_escala_ausente_e_contraditoria_tem_estado_proprio() {
    let rows = mixed_rows(|c| c);
    let defs = vec![
        quantitative("x"),
        json!({"key":"z","label":"z","unit":"","representation":"proxy"}),
        json!({"key":"d","label":"d","unit":"","representation":"dichotomous"}),
        coded("c", &[(1.0, "Baixo"), (1.0, "Alto"), (2.0, "Médio")]),
    ];
    let support = supports(&request(
        rows.clone(),
        &["x", "z", "d", "c"],
        defs,
        vec![json!({"x":80.0,"z":3.0,"d":1.0,"c":2.0})],
    ));
    let variables = support[0]["coverage"]["variables"].as_array().unwrap();
    assert_eq!(variables[0]["semantics_status"], "scale_missing");
    assert!(variables[0]["subject_state"]["meaning"].is_null());
    assert_eq!(variables[1]["semantics_status"], "contradictory_scale");
    // Sem semântica declarada não se afirma "observado": o estado fica sem leitura de domínio.
    assert_eq!(variables[0]["subject_state"]["status"], "semantics_unavailable");
    assert_eq!(support[0]["coverage"]["combination"]["status"], "semantics_unavailable");
    assert_eq!(support[0]["hull"]["omitted_dimensions"][0]["variable"], "z");

    let defs = vec![
        quantitative("x"),
        quantitative("z"),
        dichotomous("d"),
        coded("c", &[(1.0, "Baixo"), (2.0, "Alto")]),
    ];
    let unknown = supports(&request(
        rows,
        &["x", "z", "d", "c"],
        defs,
        vec![json!({"x":80.0,"z":3.0,"d":1.0,"c":3.0})],
    ));
    let code = &unknown[0]["coverage"]["variables"][1];
    assert_eq!(code["subject_state"]["status"], "outside_declared_domain");
    assert_eq!(unknown[0]["coverage"]["combination"]["status"], "outside_declared_domain");
}

#[test]
fn sem_dimensao_numerica_a_geometria_nao_se_aplica() {
    let rows: Vec<Value> = (0..10)
        .map(|i| {
            let i = i as f64;
            json!({"d":(i as i64 % 2) as f64,"c":1.0 + (i as i64 % 3) as f64,"y":10.0 + i + (i * 1.1).sin()})
        })
        .collect();
    let defs = vec![dichotomous("d"), coded("c", &[(1.0, "A"), (2.0, "B"), (3.0, "C")])];
    let support = supports(&request(rows, &["d", "c"], defs, vec![json!({"d":1.0,"c":2.0})]));
    assert_eq!(support[0]["hull"]["status"], "not_applicable");
    assert_eq!(support[0]["neighbors"]["status"], "not_applicable");
    assert_eq!(support[0]["coverage"]["status"], "computed");
}

#[test]
fn y_diferente_nao_muda_suporte_e_unidade_coerente_nao_muda_a_geometria() {
    let subject = vec![json!({"a":1.5,"b":1.5})];
    let defs = || vec![quantitative("a"), quantitative("b")];
    let base = supports(&request(triangle_rows(), &["a", "b"], defs(), subject.clone()));
    let other_y: Vec<Value> = triangle_rows()
        .into_iter()
        .map(|mut r| {
            r["y"] = json!(r["y"].as_f64().unwrap() * 3.0 - 7.0 + r["a"].as_f64().unwrap().cos());
            r
        })
        .collect();
    let changed = supports(&request(other_y, &["a", "b"], defs(), subject));
    for key in ["support_hash", "leverage", "hull", "neighbors", "coverage"] {
        assert_eq!(base[0][key], changed[0][key], "{key} dependeu de Y");
    }
    let scaled: Vec<Value> = triangle_rows()
        .into_iter()
        .map(|mut r| {
            r["a"] = json!(r["a"].as_f64().unwrap() * 1000.0);
            r
        })
        .collect();
    let rescaled =
        supports(&request(scaled, &["a", "b"], defs(), vec![json!({"a":1500.0,"b":1.5})]));
    assert_ne!(base[0]["support_hash"], rescaled[0]["support_hash"]);
    assert_eq!(base[0]["hull"]["membership"], rescaled[0]["hull"]["membership"]);
    let (m0, m1) = (
        base[0]["hull"]["margin"].as_f64().unwrap(),
        rescaled[0]["hull"]["margin"].as_f64().unwrap(),
    );
    assert!((m0 - m1).abs() <= 1e-7);
}

#[test]
fn degeneracao_e_dimensao_constante_no_estrato_viram_indisponibilidade() {
    // Colineares só no estrato d=1 (z = 2x); a matriz global do modelo segue regular.
    let rows: Vec<Value> = (0..10)
        .map(|i| {
            let x = i as f64;
            let d = if i < 5 { 0.0 } else { 1.0 };
            let z = if d == 1.0 { 2.0 * x } else { (x * 1.9).sin() * 5.0 };
            json!({"x":x,"z":z,"d":d,"y":4.0 + x + 3.0 * d + (x * 2.7).cos()})
        })
        .collect();
    let defs = vec![quantitative("x"), quantitative("z"), dichotomous("d")];
    let collinear = supports(&request_mixed(rows, defs, json!({"x":7.0,"z":14.0,"d":1.0})));
    assert_eq!(collinear[0]["hull"]["reason_code"], "affine_rank");
    assert!(collinear[0]["hull"].get("membership").is_none());
    assert_eq!(collinear[0]["neighbors"]["status"], "computed");

    // Constante no estrato: todos os elementos com d=1 têm z = 3.
    let rows: Vec<Value> = (0..10)
        .map(|i| {
            let x = i as f64;
            let d = if i < 5 { 0.0 } else { 1.0 };
            json!({"x":x,"z":if d == 1.0 {3.0} else {x},"d":d,"y":2.0 + x + 4.0 * d + (x * 1.7).sin()})
        })
        .collect();
    let defs = vec![quantitative("x"), quantitative("z"), dichotomous("d")];
    let support = supports(&request_mixed(rows, defs, json!({"x":7.0,"z":3.0,"d":1.0})));
    assert_eq!(support[0]["hull"]["reason_code"], "constant_dimension");
    assert_eq!(support[0]["neighbors"]["reason_code"], "constant_dimension");
    assert_eq!(support[0]["leverage"]["status"], "computed");
}

#[test]
fn mesma_posicao_com_avaliandos_distintos_tem_identidades_distintas() {
    let same = json!({"a":0.5,"b":0.5});
    let support = supports(&request(
        triangle_rows(),
        &["a", "b"],
        vec![quantitative("a"), quantitative("b")],
        vec![same.clone(), same],
    ));
    assert_ne!(support[0]["support_hash"], support[1]["support_hash"]);
    assert_eq!(support[0]["hull"], support[1]["hull"]);
    assert_eq!(support[0]["subject_property_id"], "s0");
}

fn request_mixed(rows: Vec<Value>, defs: Vec<Value>, subject: Value) -> RegressionRequest {
    request(rows, &["x", "z", "d"], defs, vec![subject])
}
