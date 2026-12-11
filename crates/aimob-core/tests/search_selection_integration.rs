//! Seleção vinculada à busca (#717, critério 9): a revisão registra a busca, o selo do
//! resultado, o candidato, o critério e a justificativa, e recusa busca obsoleta.

use aimob_core::models::ExecutionMethod;
use aimob_core::models::{Appraisal, Execution, ExecutionStatus};
use aimob_core::{AppraisalService, LocalFsBlobStore, SqliteStore, domain::Document};
use serde_json::{Value, json};
use tempfile::{TempDir, tempdir};
use uuid::Uuid;

const WHY: Option<&str> = Some("Escolha entre as combinações examinadas.");

type Service = AppraisalService<SqliteStore, LocalFsBlobStore>;

fn terreno_referencia() -> Value {
    let fixture: Value =
        serde_json::from_str(include_str!("../../../test/fixtures/terreno-referencia.json"))
            .unwrap();
    let mut document = fixture["document"].clone();
    document["baseDate"] = json!("2026-12-11");
    document["subjects"][0]["id"] = json!(Uuid::from_u128(717));
    document
}

fn service() -> (TempDir, Service) {
    let dir = tempdir().unwrap();
    let service = AppraisalService::new(
        SqliteStore::open_in_memory().unwrap(),
        LocalFsBlobStore::new(dir.path().join("blobs")).unwrap(),
    );
    (dir, service)
}

fn document(wire: Value) -> Document {
    serde_json::from_value(wire).expect("documento válido")
}

/// Avaliação com uma busca concluída sobre a revisão atual.
fn searched(service: &Service, wire: Value) -> (Appraisal, Execution) {
    let appraisal = service.create_appraisal(document(wire)).unwrap();
    let search =
        service.run_method(appraisal.id, ExecutionMethod::ModelSearch, appraisal.revision).unwrap();
    assert_eq!(search.status, ExecutionStatus::Completed);
    (appraisal, search)
}

/// Rascunho com o modelo do candidato aplicado e o vínculo à busca.
fn chosen(
    appraisal: &Appraisal,
    search: &Execution,
    index: usize,
    justification: Option<&str>,
) -> Value {
    let result = search.result.as_ref().unwrap();
    let candidate = &result["candidates"][index];
    let metric = result["ranking_metric"].as_str().unwrap();
    let mut wire = serde_json::to_value(&appraisal.document).unwrap();
    let variables = candidate["variables"].as_array().unwrap();
    wire["independentVariables"] = json!(variables.iter().map(|v| &v["key"]).collect::<Vec<_>>());
    wire["transformations"] = variables
        .iter()
        .map(|v| (v["key"].as_str().unwrap().to_string(), v["transform"].clone()))
        .collect();
    wire["dependentTransformation"] = candidate["dependent_transform"].clone();
    wire["searchSelection"] = json!({
        "executionId": search.id,
        "resultHash": search.result_hash,
        "candidateHash": candidate["candidate_hash"],
        "criterion": {"metric": metric, "value": candidate[metric]},
        "model": {"dependentTransformation": candidate["dependent_transform"], "variables": variables},
    });
    if let Some(text) = justification {
        wire["searchSelection"]["justification"] = json!(text);
    }
    wire
}

fn save(service: &Service, appraisal: &Appraisal, wire: Value) -> Result<Appraisal, String> {
    service
        .update_appraisal(
            appraisal.id,
            appraisal.revision,
            document(wire),
            "Escolha do candidato da busca.",
        )
        .map_err(|error| error.to_string())
}

#[test]
fn a_escolha_grava_busca_selo_candidato_e_criterio_e_a_regressao_segue() {
    let (_dir, service) = service();
    let (appraisal, search) = searched(&service, terreno_referencia());
    let saved = save(&service, &appraisal, chosen(&appraisal, &search, 1, WHY)).unwrap();
    let selection = saved.document.search_selection.as_ref().unwrap();
    let candidate = &search.result.as_ref().unwrap()["candidates"][1];
    assert_eq!(selection.execution_id, search.id);
    assert_eq!(Some(&selection.result_hash), search.result_hash.as_ref());
    assert_eq!(candidate["candidate_hash"], selection.candidate_hash.as_str());
    assert_eq!(candidate[selection.criterion.metric.as_str()], selection.criterion.value);
    let regression =
        service.run_method(appraisal.id, ExecutionMethod::Regression, saved.revision).unwrap();
    assert_eq!(regression.status, ExecutionStatus::Completed);
    // Revisão seguinte que não toca a escolha nem o modelo não é reconferida.
    let mut next = serde_json::to_value(&saved.document).unwrap();
    next["purpose"] = json!("Garantia");
    assert!(save(&service, &saved, next).is_ok());
}

#[test]
fn criterio_candidato_e_busca_precisam_conferir_com_a_mesa_selada() {
    let (_dir, service) = service();
    let (appraisal, search) = searched(&service, terreno_referencia());
    let mut value = chosen(&appraisal, &search, 0, WHY);
    value["searchSelection"]["criterion"]["value"] = json!(1.0);
    assert!(save(&service, &appraisal, value).unwrap_err().contains("critério da escolha"));
    let mut metric = chosen(&appraisal, &search, 0, WHY);
    metric["searchSelection"]["criterion"]["metric"] = json!("adjusted_r_squared");
    assert!(save(&service, &appraisal, metric).unwrap_err().contains("critério da escolha"));
    let mut unknown = chosen(&appraisal, &search, 0, WHY);
    unknown["searchSelection"]["candidateHash"] = json!("outro");
    assert!(save(&service, &appraisal, unknown).unwrap_err().contains("não está na mesa"));
    let mut seal = chosen(&appraisal, &search, 0, WHY);
    seal["searchSelection"]["resultHash"] = json!("0".repeat(64));
    assert!(save(&service, &appraisal, seal).unwrap_err().contains("selo do resultado"));
    let mut other = chosen(&appraisal, &search, 0, WHY);
    other["searchSelection"]["executionId"] = json!(Uuid::from_u128(1));
    assert!(save(&service, &appraisal, other).unwrap_err().contains("busca de modelos concluída"));
    let mut model = chosen(&appraisal, &search, 0, WHY);
    model["searchSelection"]["model"]["dependentTransformation"] = json!("log");
    model["dependentTransformation"] = json!("log");
    assert!(save(&service, &appraisal, model).unwrap_err().contains("modelo registrado"));
}

#[test]
fn busca_de_outra_avaliacao_nao_ancora_a_escolha() {
    let (_dir, service) = service();
    let (_, search) = searched(&service, terreno_referencia());
    let (appraisal, own) = searched(&service, terreno_referencia());
    let mut wire = chosen(&appraisal, &own, 0, WHY);
    wire["searchSelection"]["executionId"] = json!(search.id);
    wire["searchSelection"]["resultHash"] = json!(search.result_hash);
    assert!(save(&service, &appraisal, wire).unwrap_err().contains("desta avaliação"));
}

#[test]
fn busca_sobre_amostra_ou_configuracao_alterada_e_obsoleta() {
    let (_dir, service) = service();
    let (appraisal, search) = searched(&service, terreno_referencia());
    let mut sample = chosen(&appraisal, &search, 0, WHY);
    sample["sample"][0]["excluded"] = json!(true);
    sample["sample"][0]["justification"] = json!("Elemento fora do mercado.");
    let refused = save(&service, &appraisal, sample).unwrap_err();
    assert!(refused.contains("amostra mudou"), "{refused}");
    let mut configuration = chosen(&appraisal, &search, 0, WHY);
    configuration["modelSearch"] = json!({
        "version": 1, "dependentTransformations": ["identity"], "transformsByVariable": {},
        "budget": 100, "maximumVariables": 4, "resultLimit": 10, "rankingCriterion": "aicc"
    });
    let refused = save(&service, &appraisal, configuration).unwrap_err();
    assert!(refused.contains("configuração da busca mudou"), "{refused}");
}

#[test]
fn busca_parcial_exige_justificativa_da_escolha() {
    let (_dir, service) = service();
    let mut wire = terreno_referencia();
    wire["modelSearch"] = json!({
        "version": 1, "dependentTransformations": ["identity"], "transformsByVariable": {},
        "budget": 5, "maximumVariables": 4, "resultLimit": 10, "rankingCriterion": "aicc"
    });
    let (appraisal, search) = searched(&service, wire);
    assert_eq!(search.result.as_ref().unwrap()["truncated"], true);
    let refused =
        save(&service, &appraisal, chosen(&appraisal, &search, 0, Some("  "))).unwrap_err();
    assert!(refused.contains("busca parcial exige justificativa"), "{refused}");
    let justified =
        chosen(&appraisal, &search, 0, Some("Escolha limitada às combinações examinadas."));
    assert!(save(&service, &appraisal, justified).is_ok());
}

#[test]
fn modelo_editado_depois_da_escolha_exige_retirar_o_vinculo() {
    let (_dir, service) = service();
    let (appraisal, search) = searched(&service, terreno_referencia());
    let saved = save(&service, &appraisal, chosen(&appraisal, &search, 0, WHY)).unwrap();
    let mut edited = serde_json::to_value(&saved.document).unwrap();
    let key = edited["independentVariables"][0].as_str().unwrap().to_string();
    let other = if edited["transformations"][&key] == "log" { "identity" } else { "log" };
    edited["transformations"][&key] = json!(other);
    let refused = save(&service, &saved, edited.clone()).unwrap_err();
    assert!(refused.contains("retire o vínculo"), "{refused}");
    edited.as_object_mut().unwrap().remove("searchSelection");
    assert!(save(&service, &saved, edited).is_ok());
}
