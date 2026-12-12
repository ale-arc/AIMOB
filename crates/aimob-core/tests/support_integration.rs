//! Suporte multivariado do avaliando (#676) no núcleo: análise vinculada à execução congelada,
//! leitura após recarregar e mudança de rascunho, metadados repassados ao motor e anotação
//! profissional ancorada no hash do suporte.

use aimob_core::models::ExecutionMethod;
use aimob_core::{
    AppraisalService, LocalFsBlobStore, SqliteStore,
    domain::Document,
    support::{self, SupportBlock, SupportNote},
};
use aimob_engine::canonical::canonical_hash;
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

fn support(execution: &aimob_core::models::Execution) -> Value {
    execution.result.as_ref().unwrap()["projections"][0]["support"].clone()
}

fn note(execution: &aimob_core::models::Execution, subject_id: Uuid, hash: &str) -> SupportNote {
    SupportNote {
        subject_id,
        block: SupportBlock::Hull,
        note: "Combinação pouco sustentada; recomendo coletar terrenos grandes na mesma zona."
            .into(),
        execution_id: execution.id,
        result_hash: execution.result_hash.clone().unwrap(),
        support_hash: hash.into(),
    }
}

#[test]
fn suporte_fica_na_execucao_congelada_e_sobrevive_a_edicao_do_rascunho() {
    let (_dir, service) = service();
    let subject_id = Uuid::new_v4();
    let appraisal = service.create_appraisal(document(subject_id)).unwrap();
    let first = service.run_method(appraisal.id, ExecutionMethod::Regression, 1).unwrap();
    let block = support(&first);
    assert_eq!(block["subject_property_id"], json!(subject_id.to_string()));
    assert_eq!(block["contract"]["contract_id"], "multivariate-support");
    // Códigos alocados sem escala: estado discreto que define o estrato, sem significado inventado.
    assert_eq!(block["stratum"]["kind"], "exact_qualitative_tuple");
    assert_eq!(block["hull"]["dimensions"], json!(["area_terreno", "benfeitorias"]));
    let coverage = block["coverage"]["variables"].as_array().unwrap();
    assert!(coverage.iter().all(|v| v["semantics_status"] == "scale_missing"));
    for key in ["ranges", "coverage", "leverage", "neighbors", "hull"] {
        assert!(block[key]["status"].is_string(), "{key} sem estado próprio");
    }

    // Recarregar devolve exatamente o mesmo conjunto.
    let reread = service.get_execution(first.id).unwrap();
    assert_eq!(support(&reread), block);

    // Editar o rascunho não reescreve a execução histórica; a nova execução tem outra identidade.
    let mut changed = appraisal.document.clone();
    changed.transformations.insert("benfeitorias".into(), "sqrt".into());
    let revised =
        service.update_appraisal(appraisal.id, 1, changed, "Troca da transformação.").unwrap();
    let second =
        service.run_method(appraisal.id, ExecutionMethod::Regression, revised.revision).unwrap();
    assert_eq!(support(&service.get_execution(first.id).unwrap()), block);
    assert_ne!(support(&second)["support_hash"], block["support_hash"]);
}

/// Blocos publicados pelo motor sob `multivariate_support/1.0.0` (commit c7ab8a18) e o hash de cada
/// um. A fixture não se regenera.
const HISTORY: &str =
    include_str!("../../../test/fixtures/multivariate-support-1.0.0-history.json");
const HISTORY_HASHES: [&str; 3] = [
    "d3b90ffca1ac4ea0dc8d08827dd335888808a4cda698d1ea166f005d7ecad776",
    "ef83cc854a5a32c2fb53c8c963b5324d1f806c91d39c47a2cc9e33eefc35e9fc",
    "de531e6ae25b649fdfdb402c54df344b78daf256cb527b3b219f61042ca4adb9",
];

#[test]
fn execucao_sob_o_contrato_1_0_0_reproduz_o_bloco_e_o_hash() {
    let (_dir, service) = service();
    let subject_id = Uuid::new_v4();
    let appraisal = service.create_appraisal(document(subject_id)).unwrap();
    let current = service.run_method(appraisal.id, ExecutionMethod::Regression, 1).unwrap();
    assert_eq!(support(&current)["contract"]["contract_version"], "1.1.0");

    let history: Value = serde_json::from_str(HISTORY).unwrap();
    let blocks = history["supports"].as_array().unwrap();
    assert_eq!(blocks.len(), HISTORY_HASHES.len());
    for (block, expected) in blocks.iter().zip(HISTORY_HASHES) {
        assert_eq!(canonical_hash(block).unwrap(), expected);
        // Execução gravada antes da 1.1.0: mesma linha, com o bloco e o selo daquele motor.
        let mut result = current.result.clone().unwrap();
        result["projections"][0]["support"] = block.clone();
        let result_hash = canonical_hash(&result).unwrap();
        let id = Uuid::new_v4();
        service
            .store()
            .connection()
            .unwrap()
            .execute(
                "INSERT INTO executions (id, appraisal_id, revision, method, input, snapshot,
                     input_hash, snapshot_hash, engine_version, status, result, result_hash, error,
                     created_at, completed_at)
                 SELECT ?1, appraisal_id, revision, method, input, snapshot, input_hash,
                     snapshot_hash, engine_version, status, ?2, ?3, error, created_at, completed_at
                 FROM executions WHERE id = ?4",
                [id.to_string(), result.to_string(), result_hash.clone(), current.id.to_string()],
            )
            .unwrap();
        let historical = service.get_execution(id).unwrap();
        assert_eq!(historical.result_hash.as_deref(), Some(result_hash.as_str()));
        assert_eq!(&support(&historical), block);
        assert_eq!(support::subject_support(&historical, subject_id), Some(block));
    }
}

#[test]
fn escala_e_codificacao_binaria_declaradas_chegam_ao_motor() {
    let (_dir, service) = service();
    let subject_id = Uuid::new_v4();
    let mut document = document(subject_id);
    let vocacao = document.variables.iter_mut().find(|v| v.key == "vocacao").unwrap();
    let codes: Vec<f64> = {
        let mut seen: Vec<f64> = Vec::new();
        for record in &document.sample {
            let value = record.values["vocacao"];
            if !seen.contains(&value) {
                seen.push(value);
            }
        }
        seen
    };
    vocacao.scale = Some(
        serde_json::from_value(json!({"description":"Vocação","criteria":"Uso predominante","source":"Zoneamento",
            "codes":codes.iter().map(|v| json!({"value":v,"meaning":format!("Vocação {v}")})).collect::<Vec<_>>()}))
        .unwrap(),
    );
    let appraisal = service.create_appraisal(document).unwrap();
    let execution = service.run_method(appraisal.id, ExecutionMethod::Regression, 1).unwrap();
    let block = support(&execution);
    let vocacao = block["coverage"]["variables"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["variable"] == "vocacao")
        .unwrap()
        .clone();
    assert_eq!(vocacao["semantics_status"], "declared");
    assert!(vocacao["subject_state"]["meaning"].as_str().unwrap().starts_with("Vocação"));
}

#[test]
fn anotacao_profissional_fica_ancorada_no_hash_do_suporte() {
    let (_dir, service) = service();
    let subject_id = Uuid::new_v4();
    let mut created = document(subject_id);
    created.support_notes = vec![SupportNote {
        subject_id,
        block: SupportBlock::Leverage,
        note: "Anotação sem execução que a sustente.".into(),
        execution_id: Uuid::new_v4(),
        result_hash: "a".repeat(64),
        support_hash: "b".repeat(64),
    }];
    assert!(service.create_appraisal(created).is_err(), "caso novo não tem execução");

    let appraisal = service.create_appraisal(document(subject_id)).unwrap();
    let execution = service.run_method(appraisal.id, ExecutionMethod::Regression, 1).unwrap();
    let hash = support(&execution)["support_hash"].as_str().unwrap().to_string();

    let mut forged = appraisal.document.clone();
    forged.support_notes = vec![note(&execution, subject_id, &"c".repeat(64))];
    assert!(
        service.update_appraisal(appraisal.id, 1, forged, "Hash de suporte divergente.").is_err()
    );

    let mut stranger = appraisal.document.clone();
    stranger.support_notes = vec![note(&execution, Uuid::new_v4(), &hash)];
    assert!(service.update_appraisal(appraisal.id, 1, stranger, "Avaliando alheio.").is_err());

    let other = service.create_appraisal(document(Uuid::new_v4())).unwrap();
    let mut crossed = other.document.clone();
    crossed.support_notes = vec![note(&execution, subject_id, &hash)];
    assert!(service.update_appraisal(other.id, 1, crossed, "Execução de outro caso.").is_err());

    let mut valid = appraisal.document.clone();
    valid.support_notes = vec![note(&execution, subject_id, &hash)];
    let saved = service
        .update_appraisal(appraisal.id, 1, valid.clone(), "Anotação do envoltório.")
        .unwrap();
    assert_eq!(saved.document.support_notes, valid.support_notes);
    // A anotação não muda a execução nem o diagnóstico.
    assert_eq!(service.get_execution(execution.id).unwrap().result_hash, execution.result_hash);

    // #752: o laudo transcreve a anotação pela execução seguinte, que reproduz o mesmo selo.
    let next =
        service.run_method(appraisal.id, ExecutionMethod::Regression, saved.revision).unwrap();
    let frozen = service.frozen_calculation(next.id).unwrap();
    let notes = support::report_notes(&frozen.document, &frozen.execution, subject_id);
    assert_eq!(notes.len(), 1);
    assert_eq!(notes[0]["block"], "hull");
    assert_eq!(notes[0]["execution_id"], json!(execution.id));
    assert!(support::report_notes(&frozen.document, &frozen.execution, Uuid::new_v4()).is_empty());
    // A revisão congelada antes da anotação continua sem ela.
    let sealed = service.frozen_calculation(execution.id).unwrap();
    assert!(support::report_notes(&sealed.document, &sealed.execution, subject_id).is_empty());
    // Resultado diferente: a anotação não se ancora na nova execução.
    let mut changed = saved.document.clone();
    changed.sample.pop();
    let changed = service
        .update_appraisal(appraisal.id, saved.revision, changed, "Elemento retirado da amostra.")
        .unwrap();
    let other_run =
        service.run_method(appraisal.id, ExecutionMethod::Regression, changed.revision).unwrap();
    let other = service.frozen_calculation(other_run.id).unwrap();
    assert_ne!(other_run.result_hash, execution.result_hash);
    assert!(support::report_notes(&other.document, &other.execution, subject_id).is_empty());

    let mut repeated = saved.document.clone();
    repeated.support_notes.push(note(&execution, subject_id, &hash));
    assert!(
        service
            .update_appraisal(appraisal.id, changed.revision, repeated, "Anotação repetida.")
            .is_err()
    );
}
