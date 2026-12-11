//! Comportamento do modelo no núcleo (#724): curva de resposta sob demanda sobre a execução
//! selada e veredito de coerência no documento, com revisão e marca de desatualização.

use aimob_core::models::{AppraisalHistoryItem, ExecutionMethod};
use aimob_core::{
    AppraisalService, LocalFsBlobStore, SqliteStore,
    domain::Document,
    model_behavior::{CoherenceVerdict, CoherenceVerdictKind},
};
use serde_json::{Value, json};
use tempfile::{TempDir, tempdir};
use uuid::Uuid;

const FIXTURE: &str = include_str!("../../../test/fixtures/terreno-referencia.json");

fn document(subject_id: Uuid) -> Document {
    let mut document: Value = serde_json::from_str::<Value>(FIXTURE).unwrap()["document"].clone();
    document["baseDate"] = json!("2026-12-10");
    document["subjects"][0]["id"] = json!(subject_id);
    serde_json::from_value(document).unwrap()
}

fn service() -> (TempDir, AppraisalService<SqliteStore, LocalFsBlobStore>) {
    let dir = tempdir().unwrap();
    let service = AppraisalService::new(
        SqliteStore::open_in_memory().unwrap(),
        LocalFsBlobStore::new(dir.path().join("blobs")).unwrap(),
    );
    (dir, service)
}

fn verdict(execution_id: Uuid, result_hash: &str) -> CoherenceVerdict {
    CoherenceVerdict {
        variable: "area_terreno".into(),
        verdict: CoherenceVerdictKind::Coherent,
        justification: "Valor cresce com a área, como no mercado de terrenos do Centro.".into(),
        execution_id,
        result_hash: result_hash.into(),
    }
}

#[test]
fn curva_de_resposta_le_a_execucao_selada_sem_mudar_o_resultado() {
    let (_dir, service) = service();
    let subject_id = Uuid::new_v4();
    let appraisal = service.create_appraisal(document(subject_id)).unwrap();
    let execution = service.run_method(appraisal.id, ExecutionMethod::Regression, 1).unwrap();
    let curve = service.response_curve(execution.id, subject_id, "area_terreno").unwrap();
    let at_subject = curve["points"]
        .as_array()
        .unwrap()
        .iter()
        .find(|point| point["is_subject"] == true)
        .unwrap()
        .clone();
    let projection = &execution.result.as_ref().unwrap()["projections"][0];
    assert_eq!(at_subject["estimate"], projection["point_estimate"]);
    assert_eq!(at_subject["confidence_interval"], projection["confidence_interval"]);
    // A leitura não toca a execução selada.
    let reread = service.get_execution(execution.id).unwrap();
    assert_eq!(reread.result_hash, execution.result_hash);
    assert!(service.response_curve(execution.id, Uuid::new_v4(), "area_terreno").is_err());
    assert!(service.response_curve(execution.id, subject_id, "inexistente").is_err());
}

#[test]
fn veredito_fica_no_documento_com_revisao_e_desatualiza_quando_o_modelo_muda() {
    let (_dir, service) = service();
    let subject_id = Uuid::new_v4();
    let appraisal = service.create_appraisal(document(subject_id)).unwrap();
    let first = service.run_method(appraisal.id, ExecutionMethod::Regression, 1).unwrap();
    let hash = first.result_hash.clone().unwrap();

    let mut with_verdict = appraisal.document.clone();
    with_verdict.model_coherence = vec![verdict(first.id, &hash)];
    let saved = service
        .update_appraisal(appraisal.id, 1, with_verdict.clone(), "Veredito de coerência da área.")
        .unwrap();
    assert_eq!(saved.revision, 2);
    assert_eq!(saved.document.model_coherence, with_verdict.model_coherence);
    let history = service.list_appraisal_history(appraisal.id).unwrap();
    assert!(
        history
            .iter()
            .filter_map(AppraisalHistoryItem::verified)
            .any(|revision| revision.revision == 2
                && revision.justification == "Veredito de coerência da área.")
    );

    // Recalcular o mesmo modelo não desatualiza o veredito.
    let same = service.run_method(appraisal.id, ExecutionMethod::Regression, 2).unwrap();
    assert!(saved.document.model_coherence[0].is_current_for(&same));

    // Mudar o modelo produz outro resultado: o veredito anterior fica desatualizado.
    let mut changed = saved.document.clone();
    changed.transformations.insert("benfeitorias".into(), "sqrt".into());
    let revised =
        service.update_appraisal(appraisal.id, 2, changed, "Troca da transformação.").unwrap();
    let second =
        service.run_method(appraisal.id, ExecutionMethod::Regression, revised.revision).unwrap();
    let kept = &revised.document.model_coherence[0];
    assert!(kept.is_current_for(&first));
    assert!(!kept.is_current_for(&second));
}

#[test]
fn veredito_exige_execucao_desta_avaliacao_e_justificativa() {
    let (_dir, service) = service();
    let subject_id = Uuid::new_v4();
    let mut created = document(subject_id);
    created.model_coherence = vec![verdict(Uuid::new_v4(), &"a".repeat(64))];
    assert!(service.create_appraisal(created).is_err(), "caso novo não tem regressão");

    let appraisal = service.create_appraisal(document(subject_id)).unwrap();
    let execution = service.run_method(appraisal.id, ExecutionMethod::Regression, 1).unwrap();
    let mut forged = appraisal.document.clone();
    forged.model_coherence = vec![verdict(execution.id, &"b".repeat(64))];
    assert!(service.update_appraisal(appraisal.id, 1, forged, "Selo divergente.").is_err());

    let mut short = appraisal.document.clone();
    let mut reading = verdict(execution.id, execution.result_hash.as_deref().unwrap());
    reading.justification = "curta".into();
    short.model_coherence = vec![reading];
    assert!(service.update_appraisal(appraisal.id, 1, short, "Justificativa curta.").is_err());

    let mut outside = appraisal.document.clone();
    let mut reading = verdict(execution.id, execution.result_hash.as_deref().unwrap());
    reading.variable = "valor_total".into();
    outside.model_coherence = vec![reading];
    assert!(service.update_appraisal(appraisal.id, 1, outside, "Não é regressora.").is_err());
}

#[test]
fn remover_a_variavel_depois_do_veredito_nao_trava_o_documento() {
    let (_dir, service) = service();
    let subject_id = Uuid::new_v4();
    let appraisal = service.create_appraisal(document(subject_id)).unwrap();
    let execution = service.run_method(appraisal.id, ExecutionMethod::Regression, 1).unwrap();
    let mut with_verdict = appraisal.document.clone();
    with_verdict.model_coherence =
        vec![verdict(execution.id, execution.result_hash.as_deref().unwrap())];
    let saved =
        service.update_appraisal(appraisal.id, 1, with_verdict, "Veredito da área.").unwrap();

    let mut removed = saved.document.clone();
    let key = "area_terreno";
    removed.variables.retain(|variable| variable.key != key);
    removed.independent_variables.retain(|variable| variable != key);
    removed.transformations.remove(key);
    for row in &mut removed.sample {
        row.values.remove(key);
    }
    for subject in &mut removed.subjects {
        subject.values.remove(key);
    }
    let revised =
        service.update_appraisal(appraisal.id, 2, removed, "Remoção da área do modelo.").unwrap();
    assert_eq!(revised.document.model_coherence.len(), 1, "o veredito histórico permanece");
    let rerun =
        service.run_method(appraisal.id, ExecutionMethod::Regression, revised.revision).unwrap();
    assert!(!revised.document.model_coherence[0].is_current_for(&rerun));
}
