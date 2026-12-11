//! Busca de modelos configurável no rascunho (#717, fatia 2): compilador, identidade da
//! execução, recusas antes de gravar e sinais esperados do cadastro.

use aimob_core::methods::prepare;
use aimob_core::models::ExecutionMethod;
use aimob_core::models::ExecutionStatus;
use aimob_core::{AppraisalService, LocalFsBlobStore, SqliteStore, domain::Document};
use aimob_engine::canonical::canonical_hash;
use serde_json::{Value, json};
use tempfile::{TempDir, tempdir};
use uuid::Uuid;

fn terreno_referencia() -> Value {
    let fixture: Value =
        serde_json::from_str(include_str!("../../../test/fixtures/terreno-referencia.json"))
            .unwrap();
    let mut document = fixture["document"].clone();
    document["baseDate"] = json!("2026-12-10");
    document["subjects"][0]["id"] = json!(Uuid::from_u128(717));
    document
}

fn configured(mut wire: Value, configuration: Value) -> Value {
    wire["modelSearch"] = configuration;
    wire
}

fn configuration() -> Value {
    json!({
        "version": 1,
        "dependentTransformations": ["sqrt"],
        "transformsByVariable": {"area_terreno": ["identity", "log", "inverse_sqrt"], "localizacao": ["identity", "square"]},
        "budget": 60,
        "maximumVariables": 3,
        "resultLimit": 5,
        "rankingCriterion": "aicc"
    })
}

fn document(wire: Value) -> Document {
    serde_json::from_value(wire).expect("documento válido")
}

fn input(wire: Value) -> Value {
    prepare(&document(wire), ExecutionMethod::ModelSearch).expect("prepara a busca").into_wire()
}

fn refusal(wire: Value) -> String {
    let parsed: Result<Document, _> = serde_json::from_value(wire);
    match parsed {
        Err(error) => error.to_string(),
        Ok(document) => match document.validate() {
            Err(error) => error.to_string(),
            Ok(()) => match prepare(&document, ExecutionMethod::ModelSearch) {
                Ok(_) => panic!("recusa"),
                Err(error) => error.to_string(),
            },
        },
    }
}

fn service() -> (TempDir, AppraisalService<SqliteStore, LocalFsBlobStore>) {
    let dir = tempdir().unwrap();
    let service = AppraisalService::new(
        SqliteStore::open_in_memory().unwrap(),
        LocalFsBlobStore::new(dir.path().join("blobs")).unwrap(),
    );
    (dir, service)
}

#[test]
fn rascunho_sem_configuracao_gera_o_pedido_historico() {
    let request = input(terreno_referencia());
    assert_eq!(
        request["candidate_variables"],
        json!(["area_terreno", "vocacao", "benfeitorias", "localizacao"])
    );
    assert_eq!(request["maximum_variables"], 4);
    assert_eq!(request["budget"], 100);
    assert_eq!(request["result_limit"], 10);
    assert_eq!(request["transforms"], json!(["identity", "log", "inverse", "sqrt"]));
    for absent in ["dependent_transformations", "transforms_by_variable", "ranking_criterion"] {
        assert!(request.get(absent).is_none(), "{absent}");
    }
}

#[test]
fn a_configuracao_chega_ao_motor_e_muda_a_identidade_da_execucao() {
    let historical = input(terreno_referencia());
    let request = input(configured(terreno_referencia(), configuration()));
    assert_eq!(request["dependent_transformations"], json!(["sqrt"]));
    assert_eq!(request["budget"], 60);
    assert_eq!(request["maximum_variables"], 3);
    assert_eq!(request["result_limit"], 5);
    assert_eq!(request["ranking_criterion"], "aicc");
    assert_eq!(
        request["transforms_by_variable"],
        json!({
            "area_terreno": ["identity", "log", "inverse_sqrt"],
            "benfeitorias": ["identity", "log", "inverse", "sqrt"],
            "localizacao": ["identity", "square"],
            "vocacao": ["identity", "log", "inverse", "sqrt"],
        })
    );
    // Entrada de variável fora do modelo é inerte: não recusa o rascunho nem chega ao motor.
    let mut stale = configuration();
    stale["transformsByVariable"]["antiga"] = json!(["log"]);
    assert_eq!(input(configured(terreno_referencia(), stale)), request);
    // Mesmos insumos, mesmo pedido; configuração diferente, identidade diferente.
    let again = input(configured(terreno_referencia(), configuration()));
    assert_eq!(canonical_hash(&request).unwrap(), canonical_hash(&again).unwrap());
    assert_ne!(canonical_hash(&request).unwrap(), canonical_hash(&historical).unwrap());
    let mut other = configuration();
    other["budget"] = json!(61);
    assert_ne!(
        canonical_hash(&input(configured(terreno_referencia(), other))).unwrap(),
        canonical_hash(&request).unwrap()
    );
}

#[test]
fn a_forma_da_configuracao_e_recusada_no_rascunho() {
    let cases = [
        ("version", json!(2), "Versão"),
        ("dependentTransformations", json!([]), "escalas de Y"),
        ("dependentTransformations", json!(["log", "log"]), "repetição"),
        ("dependentTransformations", json!(["cubic"]), "cubic"),
        ("transformsByVariable", json!({"area_terreno": ["cubic"]}), "Área Terreno"),
        ("transformsByVariable", json!({"area_terreno": []}), "Área Terreno"),
        ("budget", json!(0), "orçamento"),
        ("maximumVariables", json!(6), "máximo de regressoras"),
        ("resultLimit", json!(0), "mesa"),
        ("rankingCriterion", json!("r_squared"), "Critério"),
    ];
    for (field, value, expected) in cases {
        let mut bad = configuration();
        bad[field] = value;
        let message = refusal(configured(terreno_referencia(), bad));
        assert!(message.contains(expected), "{field}: {message}");
    }
    let mut between = configuration();
    between["dependentTransformations"] = json!(["sqrt", "log"]);
    between["rankingCriterion"] = json!("adjusted_r_squared");
    assert!(refusal(configured(terreno_referencia(), between)).contains("uma escala de Y"));
    let mut unknown = configuration();
    unknown["seed"] = json!(7);
    assert!(refusal(configured(terreno_referencia(), unknown)).contains("seed"));
}

#[test]
fn escala_incomparavel_e_orcamento_curto_sao_recusados_sem_gravar_execucao() {
    let (_dir, service) = service();
    let mut zero = terreno_referencia();
    zero["sample"][0]["values"]["valor_total"] = json!(0.0);
    let mut scales = configuration();
    scales["dependentTransformations"] = json!(["identity", "square"]);
    let appraisal = service.create_appraisal(document(configured(zero, scales))).unwrap();
    let message = service
        .run_method(appraisal.id, ExecutionMethod::ModelSearch, 1)
        .err()
        .unwrap()
        .to_string();
    assert!(message.contains("jacobiano"), "{message}");

    let mut short = configuration();
    short["dependentTransformations"] = json!(["identity", "log", "sqrt"]);
    short["budget"] = json!(2);
    let other =
        service.create_appraisal(document(configured(terreno_referencia(), short))).unwrap();
    let message =
        service.run_method(other.id, ExecutionMethod::ModelSearch, 1).err().unwrap().to_string();
    assert!(message.contains("Orçamento"), "{message}");

    for id in [appraisal.id, other.id] {
        assert!(service.list_executions(id).unwrap().is_empty(), "nada foi enfileirado");
    }
}

#[test]
fn varias_escalas_ordenam_pelo_aicc_na_escala_original() {
    let (_dir, service) = service();
    let mut scales = configuration();
    scales["dependentTransformations"] = json!(["identity", "log", "sqrt"]);
    let appraisal =
        service.create_appraisal(document(configured(terreno_referencia(), scales))).unwrap();
    let execution = service.run_method(appraisal.id, ExecutionMethod::ModelSearch, 1).unwrap();
    assert_eq!(execution.status, ExecutionStatus::Completed);
    let result = execution.result.unwrap();
    assert_eq!(result["ranking_metric"], "aicc_original_scale");
    assert_eq!(result["dependent_transforms"], json!(["identity", "log", "sqrt"]));
    assert_eq!(
        result["search_configuration"]["scale_budgets"][2],
        json!({"transform": "sqrt", "budget": 20})
    );
}

#[test]
fn sinal_esperado_contrario_aparece_em_recusadas_por_sinal() {
    let (_dir, service) = service();
    let mut wire = terreno_referencia();
    wire["variables"][0]["expectedSign"] = json!("negative");
    wire["variables"][0]["signJustification"] = json!("Teste: sinal contrário ao do mercado.");
    let appraisal = service.create_appraisal(document(wire)).unwrap();
    let execution = service.run_method(appraisal.id, ExecutionMethod::ModelSearch, 1).unwrap();
    let result = execution.result.unwrap();
    assert_eq!(
        result["search_configuration"]["expected_signs"],
        json!({"area_terreno": "negative"})
    );
    assert!(result["rejected_by_sign"].as_u64().unwrap() > 0, "{}", result["rejected_by_sign"]);
}

/// Amostra de referência de 30 dados: com o quadrado permitido em `localizacao`, a busca
/// alcança o candidato 2 da referência (√Y; √área, 1/topografia, localização²).
#[test]
fn com_quadrado_em_localizacao_a_busca_alcanca_o_candidato_2_da_referencia() {
    let fixture: Value =
        serde_json::from_str(include_str!("../../../test/fixtures/amostra-referencia-30.json"))
            .unwrap();
    let variable = |key: &str, label: &str, representation: &str| json!({"key": key, "label": label, "unit": "", "representation": representation});
    let sample: Vec<Value> = fixture["sample"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| {
            json!({"id": row["id"], "values": row["values"], "excluded": row["excluded"],
                "justification": if row["excluded"] == true { "Exclusão preservada da amostra de referência." } else { "" },
                "source": "Amostra de referência"})
        })
        .collect();
    let transforms = json!(["identity", "log", "inverse", "sqrt"]);
    let wire = json!({
        "title": "Amostra de referência", "purpose": "Determinação de valor de mercado",
        "objective": "Reprodução da inspeção", "baseDate": "2026-10-03",
        "dependent": {"key": "valor_total", "label": "Valor total", "unit": "R$", "representation": "quantitative"},
        "variables": [variable("area", "Área", "quantitative"), variable("topografia", "Topografia", "allocated_code"),
            variable("localizacao", "Localização", "allocated_code")],
        "subjects": [{"id": Uuid::new_v4(), "designation": "Avaliando", "values": fixture["subject"]}],
        "sample": sample,
        "independentVariables": ["area", "topografia", "localizacao"],
        "transformations": {"area": "sqrt", "topografia": "inverse", "localizacao": "square"},
        "dependentTransformation": "sqrt",
        "modelSearch": {
            "version": 1, "dependentTransformations": ["sqrt"],
            "transformsByVariable": {"area": transforms, "topografia": transforms,
                "localizacao": ["identity", "log", "inverse", "sqrt", "square"]},
            "budget": 500, "maximumVariables": 3, "resultLimit": 50, "rankingCriterion": "aicc"
        }
    });
    let without_square = {
        let mut wire = wire.clone();
        wire["modelSearch"]["transformsByVariable"]["localizacao"] = transforms.clone();
        wire
    };
    let target = json!([
        {"key": "area", "transform": "sqrt"},
        {"key": "topografia", "transform": "inverse"},
        {"key": "localizacao", "transform": "square"}
    ]);
    let run = |wire: Value| {
        prepare(&document(wire), ExecutionMethod::ModelSearch)
            .unwrap()
            .execute()
            .unwrap()
            .into_wire()
    };
    let contains = |result: &Value| {
        result["candidates"].as_array().unwrap().iter().any(|c| c["variables"] == target)
    };
    let with = run(wire);
    assert_eq!(with["truncated"], false);
    assert!(contains(&with), "o candidato 2 da referência entra no espaço buscado");
    assert!(!contains(&run(without_square)), "sem o quadrado, ele fica de fora");
}
