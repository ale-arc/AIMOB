//! Exclusão assistida: lote gera decisões individuais e sugestão obsoleta é inaplicável.

use aimob_core::models::ExecutionMethod;
use aimob_core::{
    AppraisalService, LocalFsBlobStore, SqliteStore,
    domain::{Document, SanitationOrigin},
};
use serde_json::{Value, json};
use tempfile::{TempDir, tempdir};
use uuid::Uuid;

const FIXTURE: &str = include_str!("../../../test/fixtures/terreno-referencia.json");

fn service() -> (AppraisalService<SqliteStore, LocalFsBlobStore>, TempDir) {
    let dir = tempdir().expect("tempdir");
    let service = AppraisalService::new(
        SqliteStore::open_in_memory().expect("sqlite"),
        LocalFsBlobStore::new(dir.path().join("blobs")).expect("blobs"),
    );
    (service, dir)
}

fn document() -> Document {
    let mut document = serde_json::from_str::<Value>(FIXTURE).unwrap()["document"].clone();
    document["baseDate"] = json!("2026-12-10");
    document["subjects"][0]["id"] = json!(Uuid::new_v4());
    serde_json::from_value(document).expect("documento válido")
}

fn origin(execution_id: Uuid, result: &Value) -> SanitationOrigin {
    SanitationOrigin {
        execution_id,
        sample_hash: result["sanitation_suggestions"]["sample_hash"].as_str().unwrap().into(),
        criterion: "studentized_residual".into(),
        statistic: Some(2.4),
        threshold: Some(2.0),
    }
}

fn exclude(document: &mut Document, id: &str, origin: SanitationOrigin) {
    let row = document.sample.iter_mut().find(|row| row.id == id).expect("elemento");
    row.excluded = true;
    row.justification = format!("Resíduo studentizado acima do limiar no elemento {id}.");
    row.sanitation = Some(origin);
}

#[test]
fn lote_gera_uma_decisao_por_elemento_e_sugestao_obsoleta_e_recusada() {
    let (service, _dir) = service();
    let appraisal = service.create_appraisal(document()).expect("criar");
    let execution =
        service.run_method(appraisal.id, ExecutionMethod::Regression, 1).expect("executar");
    let result = execution.result.clone().expect("resultado");
    assert_eq!(result["sanitation_suggestions"]["sample_hash"], appraisal.sample_hash.as_str());
    let ids: Vec<String> = result["observations"]
        .as_array()
        .unwrap()
        .iter()
        .take(3)
        .map(|row| row["element_id"].as_str().unwrap().to_string())
        .collect();

    let mut batch = appraisal.document.clone();
    exclude(&mut batch, &ids[0], origin(execution.id, &result));
    exclude(&mut batch, &ids[1], origin(execution.id, &result));
    let saved = service
        .update_appraisal(appraisal.id, 1, batch, "Exclusão assistida de dois elementos.")
        .expect("lote aceito");
    let excluded: Vec<_> = saved.document.sample.iter().filter(|row| row.excluded).collect();
    assert_eq!(excluded.len(), 2);
    for row in &excluded {
        assert!(row.justification.contains(&row.id), "justificativa própria de {}", row.id);
        assert_eq!(row.sanitation.as_ref().unwrap().execution_id, execution.id);
    }
    assert_ne!(saved.sample_hash, appraisal.sample_hash);

    // A amostra mudou: a mesma execução não pode mais motivar exclusão.
    let mut stale = saved.document.clone();
    exclude(&mut stale, &ids[2], origin(execution.id, &result));
    let error = service
        .update_appraisal(appraisal.id, 2, stale, "Exclusão com sugestão antiga.")
        .expect_err("sugestão obsoleta");
    assert!(error.to_string().contains("obsoleta"), "{error}");

    // Revisões seguintes preservam as origens já gravadas sem revalidá-las.
    let mut retitled = saved.document.clone();
    retitled.title = "Terreno BH revisado".into();
    service
        .update_appraisal(appraisal.id, 2, retitled, "Ajuste do título do caso.")
        .expect("título");
}

#[test]
fn origem_exige_execucao_do_caso_que_examinou_o_elemento() {
    let (service, _dir) = service();
    let appraisal = service.create_appraisal(document()).expect("criar");
    let execution =
        service.run_method(appraisal.id, ExecutionMethod::Regression, 1).expect("executar");
    let result = execution.result.clone().unwrap();

    let mut forged = appraisal.document.clone();
    let mut fake = origin(execution.id, &result);
    fake.execution_id = Uuid::new_v4();
    let id = forged.sample[0].id.clone();
    exclude(&mut forged, &id, fake);
    assert!(
        service.update_appraisal(appraisal.id, 1, forged, "Origem inexistente informada.").is_err()
    );

    let mut restored = appraisal.document.clone();
    restored.sample[0].sanitation = Some(origin(execution.id, &result));
    let error = service
        .update_appraisal(appraisal.id, 1, restored, "Origem sem exclusão do elemento.")
        .expect_err("origem só acompanha exclusão");
    assert!(error.to_string().contains("Origem de saneamento"), "{error}");
}
