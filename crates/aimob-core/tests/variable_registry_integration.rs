//! Cadastro de variáveis completo (#714): texto, categoria e base de Y, metadados, codificação
//! binária, sinais esperados, agrupamentos e interações.

use aimob_core::models::ExecutionMethod;
use aimob_core::models::ExecutionStatus;
use aimob_core::{
    AppraisalService, LocalFsBlobStore, SqliteStore, domain::Document, dossier, methods::prepare,
    sample_import,
};
use aimob_engine::canonical::canonical_hash;
use serde_json::{Value, json};
use tempfile::tempdir;
use uuid::Uuid;

const BAIRROS: [&str; 6] = ["Centro", "Savassi", "Prado", "Centro", "Savassi", "Prado"];
const PADROES: [f64; 6] = [1.0, 2.0, 1.0, 2.0, 1.0, 2.0];

fn new_service() -> (tempfile::TempDir, AppraisalService<SqliteStore, LocalFsBlobStore>) {
    let dir = tempdir().expect("tempdir");
    let store = SqliteStore::open_in_memory().expect("sqlite");
    let blobs = LocalFsBlobStore::new(dir.path().join("blobs")).expect("blobs");
    (dir, AppraisalService::new(store, blobs))
}

/// Documento no formato gravado antes da #714: nenhum campo novo.
fn legacy_wire(subject_id: Uuid) -> Value {
    let sample: Vec<_> = [
        (60.0, 6000.0),
        (65.0, 6337.0),
        (70.0, 6674.0),
        (75.0, 6600.0),
        (80.0, 6937.0),
        (85.0, 7274.0),
    ]
    .iter()
    .enumerate()
    .map(|(index, (area, price))| {
        json!({
            "id": format!("E-{}", index + 1),
            "values": { "area": area, "unit_price": price },
            "excluded": false,
            "justification": "",
            "source": "Caso de referência"
        })
    })
    .collect();
    json!({
        "title": "Apartamento Savassi",
        "purpose": "Determinação do valor de mercado",
        "objective": "Avaliação de imóvel urbano",
        "baseDate": "2026-11-21",
        "dependent": {"key": "unit_price", "label": "Valor unitário", "unit": "R$/m²", "representation": "quantitative"},
        "variables": [{"key": "area", "label": "Área privativa", "unit": "m²", "representation": "quantitative"}],
        "subjects": [{"id": subject_id, "designation": "Apartamento 101", "values": {"area": 72.0}}],
        "sample": sample,
        "independentVariables": ["area"],
        "transformations": {"area": "identity"},
        "dependentTransformation": "identity",
        "confidenceLevel": 0.8,
        "factors": null
    })
}

fn document(wire: Value) -> Document {
    serde_json::from_value(wire).expect("documento válido")
}

/// Acrescenta bairro (texto), padrão (código), as dicotômicas derivadas e os agrupamentos.
fn registry_wire(subject_id: Uuid) -> Value {
    let mut wire = legacy_wire(subject_id);
    for (index, row) in wire["sample"].as_array_mut().expect("amostra").iter_mut().enumerate() {
        row["textValues"] = json!({ "bairro": BAIRROS[index] });
        row["values"]["padrao"] = json!(PADROES[index]);
    }
    wire["subjects"][0]["textValues"] = json!({ "bairro": "Savassi" });
    wire["subjects"][0]["values"]["padrao"] = json!(2.0);
    let variables = wire["variables"].as_array_mut().expect("variáveis");
    variables.extend([
        json!({"key": "bairro", "label": "Bairro", "unit": "", "representation": "text"}),
        json!({"key": "padrao", "label": "Padrão", "unit": "", "representation": "allocated_code",
               "scale": {"description": "Padrão construtivo", "criteria": "Vistoria", "source": "Tabela local",
                         "codes": [{"value": 1.0, "meaning": "Normal"}, {"value": 2.0, "meaning": "Alto"}]}}),
        json!({"key": "bairro_savassi", "label": "Bairro = Savassi", "unit": "", "representation": "dichotomous",
               "derivation": {"kind": "indicator", "source": "bairro", "category": "Savassi"}}),
        json!({"key": "bairro_prado", "label": "Bairro = Prado", "unit": "", "representation": "dichotomous",
               "derivation": {"kind": "indicator", "source": "bairro", "category": "Prado"}}),
        json!({"key": "padrao_alto", "label": "Padrão = 2", "unit": "", "representation": "dichotomous",
               "derivation": {"kind": "indicator", "source": "padrao", "category": "2"}}),
    ]);
    wire["groupings"] = json!([
        {"key": "bairro", "label": "Bairro", "source": "bairro", "reference": "Centro",
         "members": ["bairro_savassi", "bairro_prado"]},
        {"key": "padrao", "label": "Padrão", "source": "padrao", "reference": "1",
         "members": ["padrao_alto"]}
    ]);
    wire
}

fn invalid_message(result: aimob_core::Result<impl std::fmt::Debug>) -> String {
    format!("{:?}", result.expect_err("deve recusar"))
}

#[test]
fn revisao_anterior_abre_valida_e_mantem_o_hash() {
    let wire = legacy_wire(Uuid::new_v4());
    let parsed = document(wire.clone());
    parsed.validate().expect("valida");
    let reserialized = serde_json::to_value(&parsed).expect("serializa");
    assert_eq!(canonical_hash(&reserialized).unwrap(), canonical_hash(&wire).unwrap());

    let fixture: Value =
        serde_json::from_str(include_str!("../../../test/fixtures/terreno-referencia.json"))
            .expect("fixture");
    let mut example = fixture["document"].clone();
    example["baseDate"] = json!("2026-12-10");
    example["subjects"][0]["id"] = json!(Uuid::new_v4());
    let parsed = document(example);
    parsed.validate().expect("exemplo de referência continua válido");
    // A gravação de antes é a serialização do núcleo; nenhum campo novo aparece nela.
    let stored = serde_json::to_value(&parsed).unwrap();
    let reopened = serde_json::to_value(document(stored.clone())).unwrap();
    assert_eq!(canonical_hash(&reopened).unwrap(), canonical_hash(&stored).unwrap());
    let text = stored.to_string();
    for field in ["textValues", "dependentCategory", "baseVariable", "groupings", "derivation"] {
        assert!(!text.contains(field), "{field} não deve aparecer em revisão antiga");
    }
}

#[test]
fn variavel_de_texto_nunca_chega_ao_motor_nem_vira_regressora() {
    let wire = registry_wire(Uuid::new_v4());
    let parsed = document(wire.clone());
    parsed.validate().expect("texto em mapa próprio é aceito");
    let input = prepare(&parsed, ExecutionMethod::Regression).expect("prepara").into_wire();
    for row in input["rows"].as_array().expect("linhas") {
        assert!(row.get("bairro").is_none());
    }
    let definitions = input["variable_definitions"].as_array().expect("definições");
    assert!(definitions.iter().all(|definition| definition["key"] != "bairro"));

    let mut as_regressor = wire.clone();
    as_regressor["independentVariables"] = json!(["area", "bairro"]);
    assert!(invalid_message(document(as_regressor).validate()).contains("não pode ser regressora"));

    let mut as_number = wire;
    as_number["sample"][0]["values"]["bairro"] = json!(1.0);
    assert!(invalid_message(document(as_number).validate()).contains("variável de texto"));
}

#[test]
fn importacao_le_coluna_de_texto_como_texto() {
    let parsed = document(registry_wire(Uuid::new_v4()));
    let input: sample_import::ImportInput = serde_json::from_value(json!({
        "csv": "id;area;unit_price;bairro;padrao\nN-1;90;7100;Lourdes;1\nN-2;95;7200;;2",
        "mode": "merge",
        "mapping": {"idColumn": "id", "stateColumn": null, "justificationColumn": null, "stateEncoding": "canonical"}
    }))
    .expect("entrada");
    let preview = serde_json::to_value(sample_import::prepare(&parsed, &input).expect("prévia"))
        .expect("serializa");
    let first = &preview["rows"][0]["incoming"];
    assert_eq!(first["textValues"], json!({"bairro": "Lourdes"}));
    assert!(first["values"].get("bairro").is_none());
    assert!(preview["rows"][1]["incoming"].get("textValues").is_none());
}

#[test]
fn y_unitario_exige_base_quantitativa_e_valor_positivo_no_avaliando() {
    let mut wire = legacy_wire(Uuid::new_v4());
    wire["dependentCategory"] = json!("unit");
    let missing = invalid_message(prepare(&document(wire.clone()), ExecutionMethod::Regression));
    assert!(missing.contains("Valor unitário") && missing.contains("variável-base"), "{missing}");

    let mut not_quantitative = registry_wire(Uuid::new_v4());
    not_quantitative["dependentCategory"] = json!("unit");
    not_quantitative["baseVariable"] = json!("padrao");
    let message =
        invalid_message(prepare(&document(not_quantitative), ExecutionMethod::Regression));
    assert!(message.contains("Padrão") && message.contains("quantitativa"), "{message}");

    wire["baseVariable"] = json!("area");
    wire["subjects"][0]["values"]["area"] = json!(0.0);
    let message = invalid_message(prepare(&document(wire.clone()), ExecutionMethod::Regression));
    assert!(message.contains("Apartamento 101") && message.contains("Área privativa"), "{message}");

    wire["subjects"][0]["values"] = json!({});
    assert!(
        invalid_message(prepare(&document(wire), ExecutionMethod::Regression))
            .contains("Apartamento 101")
    );
}

#[test]
fn execucao_expoe_o_total_derivado_com_memoria_sem_trocar_o_valor_modelado() {
    let (_dir, service) = new_service();
    let subject_id = Uuid::new_v4();
    let mut wire = legacy_wire(subject_id);
    wire["dependentCategory"] = json!("unit");
    wire["baseVariable"] = json!("area");
    let appraisal = service.create_appraisal(document(wire)).expect("cria");
    let execution =
        service.run_method(appraisal.id, ExecutionMethod::Regression, 1).expect("executa");
    let conversion = execution.conversions.first().expect("conversão do avaliando");
    assert_eq!(conversion.subject_id, subject_id);
    assert_eq!(conversion.derived_category, "total");
    assert_eq!(conversion.base_value, 72.0);
    assert_eq!(conversion.modeled_unit, "R$/m²");
    assert!((conversion.derived_value - conversion.modeled_value * 72.0).abs() < 1e-9);
    assert!(conversion.formula.contains("Área privativa"));

    let projection = &execution.result.as_ref().expect("resultado")["projections"][0];
    assert_eq!(projection["point_estimate"].as_f64(), Some(conversion.modeled_value));
    assert_eq!(service.get_execution(execution.id).unwrap().conversions, execution.conversions);
    assert_eq!(
        service.list_executions(appraisal.id).unwrap()[0].verified().unwrap().conversions,
        execution.conversions
    );
}

#[test]
fn casas_decimais_nao_alteram_valores_nem_seu_hash() {
    let wire = legacy_wire(Uuid::new_v4());
    let mut with_metadata = wire.clone();
    with_metadata["variables"][0]["decimals"] = json!(0);
    with_metadata["variables"][0]["description"] = json!("Área privativa do registro");
    with_metadata["variables"][0]["distribution"] = json!("continuous");
    let parsed = document(with_metadata.clone());
    parsed.validate().expect("metadados válidos");
    let stored = serde_json::to_value(&parsed).unwrap();
    assert_eq!(stored["variables"][0]["decimals"], json!(0));
    assert_eq!(stored["variables"][0]["description"], json!("Área privativa do registro"));
    assert_eq!(
        canonical_hash(&stored["sample"]).unwrap(),
        canonical_hash(&wire["sample"]).unwrap()
    );
    assert_eq!(stored["subjects"], wire["subjects"]);

    with_metadata["variables"][0]["decimals"] = json!(11);
    assert!(invalid_message(document(with_metadata).validate()).contains("Casas decimais"));
}

#[test]
fn codificacao_binaria_deriva_dicotomicas_e_recusa_digitacao() {
    let mut wire = registry_wire(Uuid::new_v4());
    wire["independentVariables"] = json!(["area", "bairro_savassi", "bairro_prado"]);
    let parsed = document(wire.clone());
    let input = prepare(&parsed, ExecutionMethod::Regression).expect("prepara").into_wire();
    let rows = input["rows"].as_array().expect("linhas");
    for (row, bairro) in rows.iter().zip(BAIRROS) {
        assert_eq!(row["bairro_savassi"], json!(if bairro == "Savassi" { 1.0 } else { 0.0 }));
        assert_eq!(row["bairro_prado"], json!(if bairro == "Prado" { 1.0 } else { 0.0 }));
    }
    assert_eq!(rows[1]["padrao_alto"], json!(1.0));
    assert_eq!(input["projections"][0]["values"]["bairro_savassi"], json!(1.0));

    let mut typed = wire.clone();
    typed["sample"][0]["values"]["bairro_savassi"] = json!(1.0);
    assert!(invalid_message(document(typed).validate()).contains("não aceita valor digitado"));

    let mut missing_source = wire;
    missing_source["sample"][2]["textValues"] = json!({});
    let message = invalid_message(prepare(&document(missing_source), ExecutionMethod::Regression));
    assert!(message.contains("bairro_savassi"), "{message}");
}

#[test]
fn sinais_declarados_chegam_ao_motor_na_busca() {
    let mut wire = legacy_wire(Uuid::new_v4());
    wire["variables"][0]["expectedSign"] = json!("positive");
    wire["variables"][0]["signJustification"] = json!("Área maior, valor total maior.");
    let input = prepare(&document(wire.clone()), ExecutionMethod::ModelSearch)
        .expect("prepara")
        .into_wire();
    assert_eq!(input["expected_signs"], json!({"area": "positive"}));
    assert!(
        prepare(&document(wire.clone()), ExecutionMethod::Regression)
            .unwrap()
            .into_wire()
            .get("expected_signs")
            .is_none()
    );

    wire["variables"][0]["expectedSign"] = json!("indeterminate");
    let input = prepare(&document(wire.clone()), ExecutionMethod::ModelSearch).unwrap().into_wire();
    assert!(input.get("expected_signs").is_none());
    wire["variables"][0]["expectedSign"] = json!("up");
    assert!(invalid_message(document(wire).validate()).contains("Sinal esperado"));
}

#[test]
fn interacao_declarada_gera_coluna_derivada_congelada_no_snapshot() {
    let (_dir, service) = new_service();
    let subject_id = Uuid::new_v4();
    let mut wire = registry_wire(subject_id);
    wire["variables"].as_array_mut().unwrap().push(json!({
        "key": "area_x_padrao_alto", "label": "Área × Padrão = 2", "unit": "", "representation": "quantitative",
        "derivation": {"kind": "product", "factors": ["area", "padrao_alto"]}
    }));
    wire["independentVariables"] = json!(["area", "area_x_padrao_alto"]);
    let parsed = document(wire.clone());
    let input = prepare(&parsed, ExecutionMethod::Regression).expect("prepara").into_wire();
    assert_eq!(input["rows"][1]["area_x_padrao_alto"], json!(65.0));
    assert_eq!(input["rows"][0]["area_x_padrao_alto"], json!(0.0));
    assert_eq!(input["projections"][0]["values"]["area_x_padrao_alto"], json!(72.0));

    let appraisal = service.create_appraisal(parsed).expect("cria");
    let execution =
        service.run_method(appraisal.id, ExecutionMethod::Regression, 1).expect("executa");
    let calculation = service.frozen_calculation(execution.id).expect("snapshot selado confere");
    let frozen = &calculation.snapshot["derivedColumns"];
    assert_eq!(frozen["sample"]["E-2"]["area_x_padrao_alto"], json!(65.0));
    assert_eq!(frozen["subjects"][subject_id.to_string()]["area_x_padrao_alto"], json!(72.0));

    let mut nested = wire;
    nested["variables"].as_array_mut().unwrap().push(json!({
        "key": "triplo", "label": "Triplo", "unit": "", "representation": "quantitative",
        "derivation": {"kind": "product", "factors": ["area_x_padrao_alto", "area"]}
    }));
    assert!(invalid_message(document(nested).validate()).contains("interação"));
}

#[test]
fn dois_agrupamentos_no_modelo_pedem_verificacao_de_interacoes() {
    let subject_id = Uuid::new_v4();
    let pending = |wire: &Value| -> Vec<String> {
        let projection =
            dossier::projection(&document(wire.clone()), subject_id).expect("projeção");
        serde_json::from_value(projection["pending"].clone()).unwrap()
    };
    let label = "Verificação de interações não registrada".to_string();
    let mut wire = registry_wire(subject_id);
    wire["independentVariables"] = json!(["area", "bairro_savassi"]);
    assert!(!pending(&wire).contains(&label), "um agrupamento só não pede verificação");

    wire["independentVariables"] = json!(["area", "bairro_savassi", "padrao_alto"]);
    assert!(pending(&wire).contains(&label));
    assert!(
        !pending(&wire).iter().any(|item| item.contains("Bairro =")),
        "dicotômica derivada não pede escala"
    );

    wire["interactionVerification"] = json!("curta");
    assert!(invalid_message(document(wire.clone()).validate()).contains("justificativa"));
    wire["interactionVerification"] =
        json!("Interação bairro × padrão testada no modelo auxiliar e não significativa.");
    document(wire.clone()).validate().expect("justificativa registrada");
    assert!(!pending(&wire).contains(&label));
}

#[test]
fn codigo_alocado_invalido_oferece_recodificar_ou_declarar_quantitativa() {
    let mut wire = registry_wire(Uuid::new_v4());
    wire["sample"][0]["values"]["padrao"] = json!(0.0);
    wire["variables"][2].as_object_mut().unwrap().remove("scale");
    let message = invalid_message(document(wire).validate());
    assert!(message.contains("Recodifique") && message.contains("quantitativa"), "{message}");
    assert!(message.contains("Padrão"), "{message}");
}

#[test]
fn agrupamento_recusa_membro_que_nao_e_dicotomica() {
    let mut wire = registry_wire(Uuid::new_v4());
    wire["groupings"][1]["members"] = json!(["area"]);
    assert!(invalid_message(document(wire.clone()).validate()).contains("Agrupamento inválido"));
    wire["groupings"][1]["members"] = json!(["bairro_prado"]);
    assert!(invalid_message(document(wire).validate()).contains("Agrupamento inválido"));
}

#[test]
fn concordancia_de_sinal_vem_do_nucleo_sem_bloquear_a_regressao() {
    let (_dir, service) = new_service();
    let mut wire = legacy_wire(Uuid::new_v4());
    wire["variables"][0]["expectedSign"] = json!("negative");
    let appraisal = service.create_appraisal(document(wire)).expect("cria");
    let execution =
        service.run_method(appraisal.id, ExecutionMethod::Regression, 1).expect("executa");
    assert_eq!(execution.status, ExecutionStatus::Completed, "sinal divergente não bloqueia");
    assert_eq!(
        execution.sign_checks,
        vec![aimob_core::variables::SignCheck {
            variable: "area".into(),
            expected: "negative".into(),
            agrees: false,
            unavailable_reason: None,
        }]
    );
    assert_eq!(service.get_execution(execution.id).unwrap().sign_checks, execution.sign_checks);
}

#[test]
fn y_total_so_deriva_unitario_com_base_quantitativa() {
    let (_dir, service) = new_service();
    let mut wire = registry_wire(Uuid::new_v4());
    wire["dependentCategory"] = json!("total");
    wire["baseVariable"] = json!("padrao");
    let appraisal = service.create_appraisal(document(wire.clone())).expect("cria");
    let execution =
        service.run_method(appraisal.id, ExecutionMethod::Regression, 1).expect("executa");
    assert!(execution.conversions.is_empty(), "código alocado não serve de base");

    wire["baseVariable"] = json!("area");
    let appraisal = service.create_appraisal(document(wire)).expect("cria");
    let execution =
        service.run_method(appraisal.id, ExecutionMethod::Regression, 1).expect("executa");
    let conversion = execution.conversions.first().expect("unitário derivado");
    assert_eq!(conversion.derived_category, "unit");
    assert!((conversion.derived_value - conversion.modeled_value / 72.0).abs() < 1e-9);
}

#[test]
fn texto_nao_conta_como_variavel_analisada_ausente() {
    let parsed = document(registry_wire(Uuid::new_v4()));
    // Sem o texto do bairro, as dicotômicas derivadas dele faltariam; aqui só o texto em si.
    let keys: Vec<String> = ["area", "bairro", "padrao"].map(String::from).to_vec();
    let empty = std::collections::BTreeMap::new();
    let record = &parsed.sample[0];
    assert!(!aimob_core::variables::lacks_analyzed_value(&parsed, &keys, &record.values, &empty));
    let mut values = record.values.clone();
    values.remove("padrao");
    assert!(aimob_core::variables::lacks_analyzed_value(
        &parsed,
        &keys,
        &values,
        &record.text_values
    ));
}
