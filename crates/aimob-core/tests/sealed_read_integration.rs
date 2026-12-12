//! Leitura selada (ADR 0049, #851): corpo alterado no banco com o selo intacto é recusado por
//! toda leitura pública do serviço que lê aquele corpo. As listas não recusam: mostram o item como
//! incidente de integridade, e cada uma tem o seu teste.
//!
//! Cada linha da tabela adultera uma parte selada de um registro por SQL, sem tocar no hash, e
//! lista as leituras que precisam recusá-la. As fatias seguintes da #851 acrescentam linhas para
//! os demais donos.

use aimob_core::{
    AppraisalService, CoreError, Decision, DecisionInput, DecisionRepo, FramingReview,
    FramingReviewInput, FramingReviewRepo, LocalFsBlobStore, Result, SealedListItem, SqliteStore,
    domain::Document,
    factor_sources::{CreateSource, NewVersion, SourceListItem},
    model_behavior::{CoherenceVerdict, CoherenceVerdictKind},
    models::{Appraisal, AppraisalHistoryItem, AppraisalListItem, ExecutionMethod},
    report_requirements::ReportModality,
    sealed_read::seal,
};
use aimob_engine::factors::source_contract::{Scope, SourceDocument};
use aimob_engine::factors::{mean_interval, sample_judgments, sanitation_preview};
use serde_json::{Value, json};
use tempfile::{TempDir, tempdir};
use uuid::Uuid;

use crate::factor_case;

type Service = AppraisalService<SqliteStore, LocalFsBlobStore>;

fn new_service() -> (TempDir, Service) {
    let dir = tempdir().expect("tempdir");
    let store = SqliteStore::open_in_memory().expect("sqlite em memória");
    let blobs = LocalFsBlobStore::new(dir.path().join("blobs")).expect("blobs");
    (dir, AppraisalService::new(store, blobs))
}

fn document(subject_id: Uuid) -> Document {
    let sample = (0..10)
        .map(|index| {
            let area = 60.0 + index as f64 * 5.0;
            let rooms = (index % 3 + 1) as f64;
            json!({
                "id": format!("E-{}", index + 1),
                "values": {
                    "area": area,
                    "rooms": rooms,
                    "unit_price": 5800.0 + area * 12.0 + rooms * 140.0 + (index % 4) as f64 * 35.0
                },
                "excluded": false,
                "justification": "",
                "source": "Caso de referência"
            })
        })
        .collect::<Vec<_>>();
    serde_json::from_value(json!({
        "title": "Apartamento Asa Norte",
        "purpose": "Determinação do valor de mercado",
        "objective": "Avaliação de imóvel urbano",
        "baseDate": "2026-11-21",
        "dependent": {
            "key": "unit_price", "label": "Valor unitário", "unit": "R$/m²",
            "representation": "quantitative"
        },
        "variables": [
            { "key": "area", "label": "Área privativa", "unit": "m²", "representation": "quantitative" },
            { "key": "rooms", "label": "Dormitórios", "unit": "un", "representation": "quantitative" }
        ],
        "subjects": [
            { "id": subject_id, "designation": "Imóvel avaliando", "values": { "area": 72.0, "rooms": 2.0 } }
        ],
        "sample": sample,
        "independentVariables": ["area", "rooms"],
        "transformations": { "area": "identity", "rooms": "identity" },
        "dependentTransformation": "identity",
        "confidenceLevel": 0.8,
        "factors": null
    }))
    .expect("documento válido")
}

/// Caso com uma execução concluída do método pedido e o avaliando que ela estima.
struct Case {
    _dir: TempDir,
    service: Service,
    appraisal: Appraisal,
    subject_id: Uuid,
    source: Uuid,
}

fn case(method: ExecutionMethod) -> Case {
    let (dir, service) = new_service();
    let subject_id = Uuid::new_v4();
    let appraisal = service.create_appraisal(document(subject_id)).expect("cria");
    let source = service.run_method(appraisal.id, method, 1).expect("executa").id;
    Case { _dir: dir, service, appraisal, subject_id, source }
}

/// Corpos que não são JSON: texto truncado e um BLOB que nem texto é.
const UNREADABLE: [&str; 2] = ["'{\"adulterado\": '", "x'ff00'"];

/// Grava ao lado da execução de origem uma cópia em que `column` foi alterado e os selos não.
fn tamper(case: &Case, column: &str) -> Uuid {
    tamper_to(case, column, &format!("json_set({column}, '$.adulterado', 1)"))
}

/// Como [`tamper`], com a expressão SQL que substitui o corpo.
fn tamper_to(case: &Case, column: &str, body: &str) -> Uuid {
    let id = Uuid::new_v4();
    let conn = case.service.store().connection().expect("conexão");
    let changed = |name: &str| if name == column { body.to_owned() } else { name.into() };
    let sql = format!(
        "INSERT INTO executions (
            id, appraisal_id, revision, method, input, snapshot,
            input_hash, snapshot_hash, engine_version, status,
            result, result_hash, error, created_at, completed_at
        )
        SELECT ?1, appraisal_id, revision, {method}, {input}, {snapshot},
               input_hash, snapshot_hash, engine_version, status,
               {result}, result_hash, error, created_at, completed_at
        FROM executions WHERE id = ?2",
        method = changed("method"),
        input = changed("input"),
        snapshot = changed("snapshot"),
        result = changed("result"),
    );
    let inserted = conn
        .execute(&sql, [id.to_string(), case.source.to_string()])
        .expect("grava a cópia adulterada");
    assert_eq!(inserted, 1);
    id
}

/// Uma leitura pública do serviço sobre o caso e a execução adulterada.
struct Read {
    name: &'static str,
    run: fn(&Case, Uuid) -> Result<()>,
}

const GET_EXECUTION: Read =
    Read { name: "get_execution", run: |case, id| case.service.get_execution(id).map(drop) };
const LIST_EXECUTIONS: Read = Read {
    name: "list_executions",
    run: |case, _| case.service.list_executions(case.appraisal.id).map(drop),
};
const FROZEN_CALCULATION: Read = Read {
    name: "frozen_calculation",
    run: |case, id| case.service.frozen_calculation(id).map(drop),
};
const RESPONSE_CURVE: Read = Read {
    name: "response_curve",
    run: |case, id| case.service.response_curve(id, case.subject_id, "area").map(drop),
};
const CONCLUSION_STATE: Read = Read {
    name: "conclusion_state",
    run: |case, _| case.service.conclusion_state(case.appraisal.id).map(drop),
};
/// Veredito de coerência ancorado na execução: a revisão lê a regressora na entrada selada.
const COHERENCE_VERDICT: Read = Read {
    name: "update_appraisal com veredito de coerência",
    run: |case, id| {
        let execution = case.service.get_execution(id)?;
        let mut document = case.appraisal.document.clone();
        document.model_coherence = vec![CoherenceVerdict {
            variable: "area".into(),
            verdict: CoherenceVerdictKind::Coherent,
            justification: "Valor cresce com a área, como no mercado local.".into(),
            execution_id: id,
            result_hash: execution.result_hash.expect("selo do resultado"),
        }];
        let reason = "Veredito de coerência da área.";
        case.service.update_appraisal(case.appraisal.id, 1, document, reason).map(drop)
    },
};
/// A regressão consulta as buscas concluídas no snapshot selado de cada uma.
const REGRESSION_AFTER_SEARCH: Read = Read {
    name: "run_method de regressão após a busca",
    run: |case, _| {
        case.service.run_method(case.appraisal.id, ExecutionMethod::Regression, 1).map(drop)
    },
};

struct Row {
    method: ExecutionMethod,
    column: &'static str,
    refused_by: &'static [Read],
    /// Leituras que não leem a parte adulterada, e a lista, que a mostra como incidente.
    passes: &'static [Read],
}

const ROWS: &[Row] = &[
    Row {
        method: ExecutionMethod::Regression,
        column: "result",
        refused_by: &[GET_EXECUTION, FROZEN_CALCULATION, RESPONSE_CURVE, CONCLUSION_STATE],
        passes: &[LIST_EXECUTIONS],
    },
    Row {
        method: ExecutionMethod::Regression,
        column: "input",
        refused_by: &[FROZEN_CALCULATION, RESPONSE_CURVE, CONCLUSION_STATE, COHERENCE_VERDICT],
        passes: &[GET_EXECUTION, LIST_EXECUTIONS],
    },
    Row {
        method: ExecutionMethod::Regression,
        column: "snapshot",
        refused_by: &[FROZEN_CALCULATION, RESPONSE_CURVE, CONCLUSION_STATE],
        passes: &[GET_EXECUTION, LIST_EXECUTIONS],
    },
    Row {
        method: ExecutionMethod::ModelSearch,
        column: "snapshot",
        refused_by: &[FROZEN_CALCULATION, CONCLUSION_STATE, REGRESSION_AFTER_SEARCH],
        passes: &[GET_EXECUTION, LIST_EXECUTIONS],
    },
];

/// Parte selada da avaliação adulterada por SQL: o documento corrente ou o de uma revisão.
#[derive(Clone, Copy, Debug)]
enum AppraisalBody {
    Current,
    Revision(i32),
}

/// Caso na revisão 2, com a regressão executada sobre a revisão 1.
fn revised_case() -> Case {
    let case = case(ExecutionMethod::Regression);
    let mut document = case.appraisal.document.clone();
    document.title = "Apartamento Asa Norte, revisto".into();
    let revised = case
        .service
        .update_appraisal(case.appraisal.id, 1, document, "Título revisto.")
        .expect("revisão 2");
    Case { appraisal: revised, ..case }
}

/// Altera o documento gravado sem tocar no selo. As revisões são imutáveis por gatilho; a
/// adulteração de fora do aplicativo o remove antes.
fn tamper_appraisal(case: &Case, body: AppraisalBody) {
    tamper_appraisal_to(case, body, "json_set(document, '$.title', 'Adulterado')");
}

/// Como [`tamper_appraisal`], com a expressão SQL que substitui o documento.
fn tamper_appraisal_to(case: &Case, body: AppraisalBody, changed: &str) {
    let conn = case.service.store().connection().expect("conexão");
    let id = case.appraisal.id.to_string();
    let updated = match body {
        AppraisalBody::Current => {
            conn.execute(&format!("UPDATE appraisals SET document = {changed} WHERE id = ?1"), [id])
        }
        AppraisalBody::Revision(revision) => {
            conn.execute_batch("DROP TRIGGER protect_appraisal_revisions_update")
                .expect("remove a proteção das revisões");
            conn.execute(
                &format!(
                    "UPDATE appraisal_revisions SET document = {changed}
                     WHERE appraisal_id = ?1 AND revision = ?2"
                ),
                [id, revision.to_string()],
            )
        }
    };
    assert_eq!(updated.expect("adultera o documento"), 1);
}

/// Uma leitura pública do serviço sobre o caso revisto; `writes` marca a que grava revisão ou
/// execução e por isso não roda sobre o caso íntegro.
struct CaseRead {
    name: &'static str,
    writes: bool,
    run: fn(&Case) -> Result<()>,
}

const GET_APPRAISAL: CaseRead = CaseRead {
    name: "get_appraisal",
    writes: false,
    run: |case| case.service.get_appraisal(case.appraisal.id).map(drop),
};
const LIST_APPRAISALS: CaseRead = CaseRead {
    name: "list_appraisals",
    writes: false,
    run: |case| case.service.list_appraisals().map(drop),
};
const HISTORY: CaseRead = CaseRead {
    name: "list_appraisal_history",
    writes: false,
    run: |case| case.service.list_appraisal_history(case.appraisal.id).map(drop),
};
const DOSSIER_REVISION_1: CaseRead = CaseRead {
    name: "dossier_projection da revisão 1",
    writes: false,
    run: |case| case.service.dossier_projection(case.appraisal.id, 1, case.subject_id).map(drop),
};
const DOSSIER_REVISION_2: CaseRead = CaseRead {
    name: "dossier_projection da revisão 2",
    writes: false,
    run: |case| case.service.dossier_projection(case.appraisal.id, 2, case.subject_id).map(drop),
};
/// A execução estima o avaliando e é anotada com o documento da revisão em que rodou.
const EXECUTION_OF_REVISION_1: CaseRead = CaseRead {
    name: "get_execution da revisão 1",
    writes: false,
    run: |case| case.service.get_execution(case.source).map(drop),
};
const EXECUTIONS_OF_REVISION_1: CaseRead = CaseRead {
    name: "list_executions com a revisão 1",
    writes: false,
    run: |case| case.service.list_executions(case.appraisal.id).map(drop),
};
const APPRAISAL_CONCLUSION: CaseRead = CaseRead {
    name: "conclusion_state",
    writes: false,
    run: |case| case.service.conclusion_state(case.appraisal.id).map(drop),
};
const UPDATE_APPRAISAL: CaseRead = CaseRead {
    name: "update_appraisal",
    writes: true,
    run: |case| {
        let document = case.appraisal.document.clone();
        case.service.update_appraisal(case.appraisal.id, 2, document, "Nova revisão.").map(drop)
    },
};
const RUN_METHOD: CaseRead = CaseRead {
    name: "run_method",
    writes: true,
    run: |case| {
        case.service.run_method(case.appraisal.id, ExecutionMethod::Regression, 2).map(drop)
    },
};

struct AppraisalRow {
    body: AppraisalBody,
    refused_by: &'static [CaseRead],
    /// Leituras que não leem o documento adulterado e por isso o deixam passar.
    passes: &'static [CaseRead],
}

const APPRAISAL_ROWS: &[AppraisalRow] = &[
    AppraisalRow {
        body: AppraisalBody::Current,
        // A listagem não recusa: mostra o item como incidente (ver o teste a seguir).
        refused_by: &[GET_APPRAISAL, APPRAISAL_CONCLUSION, UPDATE_APPRAISAL, RUN_METHOD],
        passes: &[LIST_APPRAISALS, HISTORY, DOSSIER_REVISION_2, EXECUTION_OF_REVISION_1],
    },
    // O histórico e a lista de execuções não recusam: mostram a revisão e a execução que rodou
    // sobre ela como incidentes (ver os testes de cada lista).
    AppraisalRow {
        body: AppraisalBody::Revision(1),
        refused_by: &[DOSSIER_REVISION_1, EXECUTION_OF_REVISION_1],
        passes: &[
            GET_APPRAISAL,
            LIST_APPRAISALS,
            HISTORY,
            DOSSIER_REVISION_2,
            EXECUTIONS_OF_REVISION_1,
        ],
    },
    AppraisalRow {
        body: AppraisalBody::Revision(2),
        refused_by: &[DOSSIER_REVISION_2],
        // O cálculo parte do documento corrente, não do da revisão de mesmo número.
        passes: &[GET_APPRAISAL, HISTORY, DOSSIER_REVISION_1, EXECUTION_OF_REVISION_1, RUN_METHOD],
    },
];

#[test]
fn every_read_of_a_tampered_appraisal_document_is_refused() {
    for row in APPRAISAL_ROWS {
        let case = revised_case();
        let reads = row.refused_by.iter().chain(row.passes);
        for read in reads.filter(|read| !read.writes) {
            (read.run)(&case).unwrap_or_else(|error| {
                panic!("{} lê o caso íntegro ({:?}): {error:?}", read.name, row.body)
            });
        }
        tamper_appraisal(&case, row.body);
        for read in row.refused_by {
            let outcome = (read.run)(&case);
            assert!(
                matches!(outcome, Err(CoreError::Integrity(_))),
                "{} deveria recusar o documento adulterado ({:?}), veio {outcome:?}",
                read.name,
                row.body,
            );
        }
        for read in row.passes {
            (read.run)(&case).unwrap_or_else(|error| {
                panic!("{} não lê {:?} e não deveria recusar: {error:?}", read.name, row.body)
            });
        }
    }
}

/// A divergência de uma avaliação não derruba a lista: as íntegras saem conferidas e a divergente
/// sai como incidente de integridade, só com a identidade e o motivo (#23).
#[test]
fn listing_shows_a_tampered_appraisal_as_an_incident_and_keeps_the_others() {
    let case = revised_case();
    let intact = case.service.create_appraisal(document(Uuid::new_v4())).expect("outra avaliação");
    tamper_appraisal(&case, AppraisalBody::Current);

    let listed = case.service.list_appraisals().expect("a lista sobrevive à divergência");
    assert_eq!(listed.len(), 2);
    let verified: Vec<Uuid> =
        listed.iter().filter_map(AppraisalListItem::verified).map(|item| item.id).collect();
    assert_eq!(verified, vec![intact.id]);
    let incident =
        listed.iter().find(|item| item.verified().is_none()).expect("a divergente vira incidente");
    let AppraisalListItem::IntegrityIncident { appraisal_id, reason } = incident else {
        unreachable!("item não conferido é incidente")
    };
    assert_eq!(*appraisal_id, case.appraisal.id);
    assert_eq!(incident.appraisal_id(), case.appraisal.id);
    assert!(reason.contains("selo"), "o motivo diz o que divergiu: {reason}");

    // Nada do conteúdo lido sai do núcleo: o incidente tem só identidade e motivo.
    let wire = serde_json::to_value(incident).expect("serializa");
    let mut keys: Vec<&str> =
        wire.as_object().expect("objeto").keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(keys, ["appraisalId", "kind", "reason"]);
    assert_eq!(wire["kind"], "integrityIncident");
    let text = wire.to_string();
    for read in ["Adulterado", "Apartamento", "sample", "documentHash"] {
        assert!(!text.contains(read), "o incidente vaza {read}: {text}");
    }

    // Abrir a divergente continua recusando.
    let opened = case.service.get_appraisal(case.appraisal.id);
    assert!(matches!(opened, Err(CoreError::Integrity(_))), "veio {opened:?}");
}

/// A divergência de uma revisão não derruba o histórico: as íntegras saem conferidas e a
/// divergente sai como incidente de integridade, só com o número e o motivo (#74).
#[test]
fn history_shows_a_tampered_revision_as_an_incident_and_keeps_the_others() {
    let case = revised_case();
    tamper_appraisal(&case, AppraisalBody::Revision(1));

    let history =
        case.service.list_appraisal_history(case.appraisal.id).expect("o histórico sobrevive");
    // A revisão divergente mantém o lugar na ordem do histórico (a mais recente primeiro).
    assert_eq!(history.iter().map(AppraisalHistoryItem::revision).collect::<Vec<_>>(), [2, 1]);
    let verified: Vec<i32> = history
        .iter()
        .filter_map(AppraisalHistoryItem::verified)
        .map(|item| item.revision)
        .collect();
    assert_eq!(verified, [2]);
    let AppraisalHistoryItem::IntegrityIncident { revision, reason } = &history[1] else {
        panic!("a revisão adulterada vira incidente: {:?}", history[1])
    };
    assert_eq!(*revision, 1);
    assert!(reason.contains("revisão 1") && reason.contains("selo"), "motivo: {reason}");

    // Nada do conteúdo lido sai do núcleo: o incidente tem só revisão, tipo e motivo.
    let wire = serde_json::to_value(&history[1]).expect("serializa");
    let mut keys: Vec<&str> =
        wire.as_object().expect("objeto").keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(keys, ["kind", "reason", "revision"]);
    assert_eq!(wire["kind"], "integrityIncident");
    let text = wire.to_string();
    for read in ["Adulterado", "Apartamento", "sample", "documentHash", "justification"] {
        assert!(!text.contains(read), "o incidente vaza {read}: {text}");
    }
    // A revisão conferida sai inteira, com o tipo ao lado dos campos da revisão.
    let verified = serde_json::to_value(&history[0]).expect("serializa");
    assert_eq!(verified["kind"], "verified");
    assert_eq!(verified["revision"], 2);
    assert_eq!(verified["document"]["title"], "Apartamento Asa Norte, revisto");

    // Abrir o conteúdo da revisão divergente continua recusando; a avaliação corrente abre.
    let opened = case.service.dossier_projection(case.appraisal.id, 1, case.subject_id);
    assert!(matches!(opened, Err(CoreError::Integrity(_))), "veio {opened:?}");
    case.service.get_appraisal(case.appraisal.id).expect("a avaliação corrente é íntegra");
}

/// O incidente serializado tem exatamente `expected` como campos e não carrega nada de `content`.
fn assert_incident_wire(incident: &impl serde::Serialize, expected: &[&str], content: &[&str]) {
    let wire = serde_json::to_value(incident).expect("serializa");
    let mut keys: Vec<&str> =
        wire.as_object().expect("objeto").keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(keys, expected);
    assert_eq!(wire["kind"], "integrityIncident");
    let text = wire.to_string();
    for read in content {
        assert!(!text.contains(read), "o incidente vaza {read}: {text}");
    }
}

/// Separa a lista nos ids conferidos e nos incidentes, cada um com a identidade e o motivo.
fn split<T>(
    listed: &[SealedListItem<T>],
    id: impl Fn(&T) -> Uuid,
) -> (Vec<Uuid>, Vec<(Uuid, &str)>) {
    let verified = listed.iter().filter_map(SealedListItem::verified).map(id).collect();
    let incidents = listed
        .iter()
        .filter_map(|item| match item {
            SealedListItem::IntegrityIncident { id, reason } => Some((*id, reason.as_str())),
            SealedListItem::Verified { .. } => None,
        })
        .collect();
    (verified, incidents)
}

/// A divergência do resultado de uma execução não derruba a lista (#115).
#[test]
fn listing_shows_a_tampered_execution_as_an_incident_and_keeps_the_others() {
    let case = case(ExecutionMethod::Regression);
    let tampered = tamper(&case, "result");

    let listed = case.service.list_executions(case.appraisal.id).expect("a lista sobrevive");
    let (verified, incidents) = split(&listed, |execution| execution.id);
    assert_eq!(verified, [case.source]);
    assert_eq!(incidents, [(tampered, "O resultado não corresponde ao hash da execução.")]);
    let incident = listed.iter().find(|item| item.verified().is_none()).expect("incidente");
    assert_incident_wire(
        incident,
        &["id", "kind", "reason"],
        &["adulterado", "inputHash", "regression", "engineVersion"],
    );

    // Abrir a divergente continua recusando.
    let opened = case.service.get_execution(tampered);
    assert!(matches!(opened, Err(CoreError::Integrity(_))), "veio {opened:?}");
}

/// A execução anotada com uma revisão divergente é incidente; a que rodou sobre outra, não (#115).
#[test]
fn listing_shows_the_executions_of_a_tampered_revision_as_incidents() {
    let case = revised_case();
    let current = case
        .service
        .run_method(case.appraisal.id, ExecutionMethod::Regression, 2)
        .expect("execução da revisão 2");
    tamper_appraisal(&case, AppraisalBody::Revision(1));

    let listed = case.service.list_executions(case.appraisal.id).expect("a lista sobrevive");
    let (verified, incidents) = split(&listed, |execution| execution.id);
    assert_eq!(verified, [current.id]);
    assert_eq!(incidents, [(case.source, "Integridade da revisão 1 divergente do selo.")]);
}

/// O selo cobre só o resultado. O método ou a revisão trocados na linha também são divergência da
/// execução: ela vira incidente, e a regressão recusada a nomeia (#132).
#[test]
fn a_tampered_execution_row_is_an_incident_and_is_named() {
    let case = case(ExecutionMethod::Regression);
    let tampered = tamper_to(&case, "method", "'factors'");
    let listed = case.service.list_executions(case.appraisal.id).expect("a lista sobrevive");
    let (verified, incidents) = split(&listed, |execution| execution.id);
    assert_eq!(verified, [case.source]);
    let [(id, reason)] = incidents[..] else { panic!("um incidente: {incidents:?}") };
    assert_eq!(id, tampered);
    assert!(reason.starts_with("O resultado selado não corresponde ao método da execução."));
    let refused = case
        .service
        .run_method(case.appraisal.id, ExecutionMethod::Regression, 1)
        .expect_err("a regressão é recusada");
    assert!(refused.to_string().contains(&tampered.to_string()), "{refused}");
}

#[test]
fn an_execution_of_a_missing_revision_is_an_incident() {
    let case = revised_case();
    let conn = case.service.store().connection().expect("conexão");
    // A exclusão de fora do aplicativo não respeita as chaves estrangeiras.
    conn.execute_batch(
        "PRAGMA foreign_keys = OFF; DELETE FROM appraisal_revisions WHERE revision = 1;",
    )
    .expect("exclui a revisão 1");
    drop(conn);
    let listed = case.service.list_executions(case.appraisal.id).expect("a lista sobrevive");
    let (verified, incidents) = split(&listed, |execution| execution.id);
    assert!(verified.is_empty());
    let reason = "A revisão da execução não confere com o registro. \
                  Revisão da avaliação não encontrada.";
    assert_eq!(incidents, [(case.source, reason)]);
}

/// O que deriva uma regra do conjunto de execuções recusa se uma diverge, e diz qual (#132).
#[test]
fn a_regression_refused_by_a_tampered_execution_names_it() {
    let rows = [
        (ExecutionMethod::ModelSearch, "result", "busca de modelos"),
        (ExecutionMethod::ModelSearch, "snapshot", "busca de modelos"),
        (ExecutionMethod::Regression, "result", "regressão"),
    ];
    for (method, column, kind) in rows {
        let case = case(method);
        let tampered = tamper(&case, column);
        let refused = case
            .service
            .run_method(case.appraisal.id, ExecutionMethod::Regression, 1)
            .expect_err("a regressão é recusada");
        assert!(matches!(refused, CoreError::Integrity(_)), "veio {refused:?}");
        let expected = format!("Execução {tampered} ({kind}) divergente do selo. ");
        assert!(refused.to_string().starts_with(&expected), "{column}: {refused}");
    }
}

#[test]
fn every_read_of_a_tampered_execution_body_is_refused() {
    for row in ROWS {
        let case = case(row.method);
        // As leituras conferem a execução íntegra; o veredito grava revisão e fica de fora.
        let reads = row.refused_by.iter().chain(row.passes);
        for read in reads.filter(|read| read.name != COHERENCE_VERDICT.name) {
            (read.run)(&case, case.source).unwrap_or_else(|error| {
                panic!("{} lê a execução íntegra ({:?}): {error:?}", read.name, row.method)
            });
        }
        let tampered = tamper(&case, row.column);
        for read in row.refused_by {
            let outcome = (read.run)(&case, tampered);
            assert!(
                matches!(outcome, Err(CoreError::Integrity(_))),
                "{} deveria recusar {} adulterado de {:?}, veio {outcome:?}",
                read.name,
                row.column,
                row.method,
            );
        }
        for read in row.passes {
            (read.run)(&case, tampered).unwrap_or_else(|error| {
                panic!("{} não lê {} e não deveria recusar: {error:?}", read.name, row.column)
            });
        }
    }
}

// Atos profissionais (#855): enquadramento e decisão, cada um selado sobre o documento inteiro.

/// Grava pelo dono um ato selado sobre a execução de origem. O documento é mínimo: o vínculo não
/// confere, mas a leitura selada vem antes do vínculo, e é só ela que a tabela mede.
fn act(case: &Case, table: &str) -> Uuid {
    let id = Uuid::new_v4();
    let document = json!({"ato": table, "subjectId": case.subject_id});
    let (hash, created_at) = (seal(&document).expect("selo"), "2026-12-11T00:00:00Z".to_string());
    let (appraisal_id, execution_id, subject_id) =
        (case.appraisal.id, case.source, case.subject_id);
    let store = case.service.store();
    match table {
        "framing_reviews" => {
            let review = FramingReview {
                id,
                appraisal_id,
                execution_id,
                subject_id,
                hash,
                document,
                created_at,
            };
            store.insert_framing_review(&review).map(drop)
        }
        _ => {
            let decision =
                Decision { id, appraisal_id, execution_id, subject_id, hash, document, created_at };
            store.insert_decision(&decision).map(drop)
        }
    }
    .expect("grava o ato");
    id
}

/// Grava ao lado do ato `source` uma cópia com o documento alterado e o selo não.
fn tamper_act(case: &Case, table: &str, source: Uuid) -> Uuid {
    tamper_act_to(case, table, source, "json_set(document, '$.adulterado', 1)")
}

/// Como [`tamper_act`], com a expressão SQL que substitui o documento.
fn tamper_act_to(case: &Case, table: &str, source: Uuid, body: &str) -> Uuid {
    let id = Uuid::new_v4();
    let sql = format!(
        "INSERT INTO {table} (
            id, appraisal_id, execution_id, subject_id, document, document_hash, created_at
        )
        SELECT ?1, appraisal_id, execution_id, subject_id,
               {body}, document_hash, created_at
        FROM {table} WHERE id = ?2"
    );
    let conn = case.service.store().connection().expect("conexão");
    let inserted =
        conn.execute(&sql, [id.to_string(), source.to_string()]).expect("grava a cópia adulterada");
    assert_eq!(inserted, 1);
    id
}

const LIST_FRAMING_REVIEWS: Read = Read {
    name: "list_framing_reviews",
    run: |case, _| case.service.list_framing_reviews(case.appraisal.id).map(drop),
};
/// A cópia de um enquadramento como rascunho lê só a origem, pelo id.
const FRAMING_COPY: Read = Read {
    name: "record_framing_review com origem",
    run: |case, id| {
        let execution = case.service.get_execution(case.source)?;
        let input: FramingReviewInput = serde_json::from_value(json!({
            "executionId": case.source,
            "subjectId": case.subject_id,
            "resultHash": execution.result_hash,
            "snapshotHash": execution.snapshot_hash,
            "profileHash": "",
            "finalGrade": null,
            "justification": "Cópia do enquadramento anterior.",
            "itemJudgments": [],
            "diagnosticReviews": [],
            "additionalRequirements": [],
            "precisionJustification": null,
            "transformedEstimand": null,
            "sourceReviewId": id,
        }))?;
        case.service.record_framing_review(case.appraisal.id, input).map(drop)
    },
};
/// A decisão lê pelo id o enquadramento que a fundamenta.
const DECISION_ON_FRAMING: Read = Read {
    name: "record_decision com enquadramento",
    run: |case, id| {
        let input = DecisionInput {
            execution_id: case.source,
            subject_id: case.subject_id,
            value: "6800.00".into(),
            justification: "Adoção sobre o enquadramento registrado.".into(),
            professional_name: String::new(),
            professional_registration: String::new(),
            framing_review_id: Some(id),
            arbitration_insufficiency: None,
        };
        case.service.record_decision(case.appraisal.id, input).map(drop)
    },
};
const LIST_DECISIONS: Read = Read {
    name: "list_decisions",
    run: |case, _| case.service.list_decisions(case.appraisal.id).map(drop),
};
/// O laudo lê a decisão pelo id.
const REPORT_READINESS: Read = Read {
    name: "report_readiness",
    run: |case, id| {
        case.service.report_readiness(case.appraisal.id, id, ReportModality::Full).map(drop)
    },
};

struct ActRow {
    table: &'static str,
    refused_by: &'static [Read],
    /// A lista do ato não recusa: mostra o divergente como incidente (ver os testes a seguir).
    list: Read,
}

const ACT_ROWS: &[ActRow] = &[
    ActRow {
        table: "framing_reviews",
        refused_by: &[FRAMING_COPY, DECISION_ON_FRAMING, CONCLUSION_STATE],
        list: LIST_FRAMING_REVIEWS,
    },
    ActRow {
        table: "decisions",
        refused_by: &[REPORT_READINESS, CONCLUSION_STATE],
        list: LIST_DECISIONS,
    },
];

#[test]
fn every_read_of_a_tampered_professional_act_is_refused() {
    for row in ACT_ROWS {
        let case = case(ExecutionMethod::Regression);
        let sound = act(&case, row.table);
        // O ato íntegro passa pela leitura selada; o vínculo do documento mínimo pode recusá-lo
        // depois, mas nunca por integridade.
        for read in row.refused_by {
            let outcome = (read.run)(&case, sound);
            assert!(
                !matches!(outcome, Err(CoreError::Integrity(_))),
                "{} recusou {} íntegro por integridade: {outcome:?}",
                read.name,
                row.table,
            );
        }
        // A cópia adulterada fica ao lado do ato íntegro.
        let tampered = tamper_act(&case, row.table, sound);
        for read in row.refused_by {
            let outcome = (read.run)(&case, tampered);
            assert!(
                matches!(outcome, Err(CoreError::Integrity(_))),
                "{} deveria recusar {} adulterado, veio {outcome:?}",
                read.name,
                row.table,
            );
        }
        (row.list.run)(&case, tampered)
            .unwrap_or_else(|error| panic!("{} deveria listar: {error:?}", row.list.name));
    }
}

/// A cópia lê só a origem: outro enquadramento divergente do caso não a impede (#132).
#[test]
fn copying_a_sound_framing_review_ignores_a_tampered_sibling() {
    let case = case(ExecutionMethod::Regression);
    let sound = act(&case, "framing_reviews");
    // O pedido mínimo é recusado depois de conferida a origem, por regra do enquadramento.
    let copy = |id| (FRAMING_COPY.run)(&case, id).expect_err("pedido mínimo").to_string();
    let before = copy(sound);
    let unknown = "Conferência de origem inexistente nesta avaliação.";
    assert_ne!(before, unknown);

    tamper_act(&case, "framing_reviews", sound);
    assert_eq!(copy(sound), before);
    assert_eq!(copy(Uuid::new_v4()), unknown);
}

/// A divergência de um enquadramento não derruba a lista (#115).
#[test]
fn listing_shows_a_tampered_framing_review_as_an_incident_and_keeps_the_others() {
    let case = case(ExecutionMethod::Regression);
    let sound = act(&case, "framing_reviews");
    let tampered = tamper_act(&case, "framing_reviews", sound);

    let listed = case.service.list_framing_reviews(case.appraisal.id).expect("a lista sobrevive");
    let (verified, incidents) = split(&listed, |review| review.id);
    assert_eq!(verified, [sound]);
    let reason = "Integridade de enquadramento profissional divergente do selo registrado.";
    assert_eq!(incidents, [(tampered, reason)]);
    let incident = listed.iter().find(|item| item.verified().is_none()).expect("incidente");
    assert_incident_wire(
        incident,
        &["id", "kind", "reason"],
        &["adulterado", "subjectId", "executionId", "document"],
    );
}

/// A divergência de uma decisão não derruba a lista (#115).
#[test]
fn listing_shows_a_tampered_decision_as_an_incident_and_keeps_the_others() {
    let case = case(ExecutionMethod::Regression);
    let sound = act(&case, "decisions");
    let tampered = tamper_act(&case, "decisions", sound);

    let listed = case.service.list_decisions(case.appraisal.id).expect("a lista sobrevive");
    let (verified, incidents) = split(&listed, |decision| decision.id);
    assert_eq!(verified, [sound]);
    let reason = "Integridade de decisão profissional divergente do selo registrado.";
    assert_eq!(incidents, [(tampered, reason)]);
    let incident = listed.iter().find(|item| item.verified().is_none()).expect("incidente");
    assert_incident_wire(
        incident,
        &["id", "kind", "reason"],
        &["adulterado", "subjectId", "executionId", "document"],
    );
}

// Fontes de fator (fatia 2 da #851): publicações e retiradas.

fn source_document() -> SourceDocument {
    serde_json::from_value(json!({
        "title": "Fonte matemática DEMO", "origin": "author_study", "authorEntity": "DEMO",
        "methodology": "Exemplo matemático limitado", "sampling": "Dados sintéticos declarados",
        "calculations": "Sem qualificação científica", "composition": "additive_with_separate_offer",
        "applicationField": {
            "characteristics": [{"key": "area", "minimum": 0.5, "maximum": 2.5,
                "inputField": {"kind": "numeric", "unit": "m²", "minimum": 0.0, "maximum": 100.0}}],
            "typologies": ["DEMO"], "regions": ["DEMO"],
            "validFrom": "2022-01-01", "validUntil": "2028-12-31"
        },
        "ascertainedAt": "2022-01-01", "reviewedAt": "2022-10-06",
        "conditions": "Somente o domínio declarado", "limitations": "DEMO sem parecer real",
        "evidenceRefs": []
    }))
    .expect("documento da fonte")
}

/// Fonte da biblioteca publicada pelo serviço, retirada quando pedido.
struct SourceCase {
    _dir: TempDir,
    service: Service,
    source: Uuid,
}

fn source_case(withdrawn: bool) -> SourceCase {
    let (dir, service) = new_service();
    let input = CreateSource {
        scope: Scope::Organization,
        appraisal_id: None,
        document: source_document(),
    };
    let source = service.create_factor_source(input).expect("publica a fonte").id;
    if withdrawn {
        service
            .withdraw_factor_source(source, "Fonte superada pelo estudo local.")
            .expect("retira");
    }
    SourceCase { _dir: dir, service, source }
}

/// Uma leitura pública do serviço sobre a fonte.
struct SourceRead {
    name: &'static str,
    run: fn(&SourceCase) -> Result<()>,
}

/// Publicar a versão seguinte lê a fonte antes de decidir.
const ADD_FACTOR_SOURCE_VERSION: SourceRead = SourceRead {
    name: "add_factor_source_version",
    run: |case| {
        let input = NewVersion { expected_version: 1, document: source_document() };
        case.service.add_factor_source_version(case.source, input).map(drop)
    },
};
/// Retirar a fonte lê a fonte antes de gravar o ato.
const WITHDRAW_FACTOR_SOURCE: SourceRead = SourceRead {
    name: "withdraw_factor_source",
    run: |case| {
        case.service.withdraw_factor_source(case.source, "Nova retirada da fonte.").map(drop)
    },
};

struct SourceRow {
    /// Tabela e coluna JSON do corpo selado, e o campo alterado por SQL.
    table: &'static str,
    column: &'static str,
    field: &'static str,
    withdrawn: bool,
}

const SOURCE_ROWS: &[SourceRow] = &[
    SourceRow {
        table: "factor_source_versions",
        column: "publication",
        field: "$.document.title",
        withdrawn: false,
    },
    SourceRow {
        table: "factor_source_versions",
        column: "publication",
        field: "$.actorId",
        withdrawn: true,
    },
    SourceRow {
        table: "factor_source_withdrawals",
        column: "act",
        field: "$.justification",
        withdrawn: true,
    },
    SourceRow {
        table: "factor_source_withdrawals",
        column: "act",
        field: "$.actorId",
        withdrawn: true,
    },
    // Campo que o tipo não conhece: também é divergência do selo, não documento inválido.
    SourceRow {
        table: "factor_source_versions",
        column: "publication",
        field: "$.desconhecido",
        withdrawn: false,
    },
    SourceRow {
        table: "factor_source_withdrawals",
        column: "act",
        field: "$.desconhecido",
        withdrawn: true,
    },
];

const SOURCE_READS: &[SourceRead] = &[ADD_FACTOR_SOURCE_VERSION, WITHDRAW_FACTOR_SOURCE];

/// Altera `field` do corpo gravado da fonte sem tocar no selo, nem o do JSON nem o da coluna.
/// A trigger de imutabilidade cai antes: a adulteração vem de fora do aplicativo.
fn tamper_source(case: &SourceCase, row: &SourceRow) {
    let body = format!("json_set({}, '{}', 'adulterado')", row.column, row.field);
    tamper_source_to(case, row, &body);
}

/// Como [`tamper_source`], com a expressão SQL que substitui o corpo.
fn tamper_source_to(case: &SourceCase, row: &SourceRow, body: &str) {
    let conn = case.service.store().connection().expect("conexão");
    conn.execute_batch(&format!("DROP TRIGGER protect_{}_update", row.table))
        .expect("derruba a trigger de imutabilidade");
    let sql = format!(
        "UPDATE {table} SET {column} = {body} WHERE source_id = ?1",
        table = row.table,
        column = row.column,
    );
    let changed = conn.execute(&sql, [case.source.to_string()]).expect("adultera");
    assert!(changed > 0, "nada adulterado em {}", row.table);
}

#[test]
fn every_read_of_a_tampered_factor_source_body_is_refused() {
    for row in SOURCE_ROWS {
        for read in SOURCE_READS {
            // A fonte íntegra não acusa adulteração; pode recusar por outra regra (fonte retirada).
            let intact = source_case(row.withdrawn);
            let outcome = (read.run)(&intact);
            assert!(
                !matches!(outcome, Err(CoreError::Integrity(_))),
                "{} acusou adulteração na fonte íntegra: {outcome:?}",
                read.name,
            );
            let tampered = source_case(row.withdrawn);
            tamper_source(&tampered, row);
            let outcome = (read.run)(&tampered);
            assert!(
                matches!(outcome, Err(CoreError::Integrity(_))),
                "{} deveria recusar {}.{} {} adulterado, veio {outcome:?}",
                read.name,
                row.table,
                row.column,
                row.field,
            );
        }
    }
}

/// A divergência de uma fonte não derruba a lista: a íntegra sai conferida e a divergente sai como
/// incidente, só com a identidade, a última versão e o motivo (#75).
#[test]
fn listing_shows_a_tampered_factor_source_as_an_incident_and_keeps_the_others() {
    for row in SOURCE_ROWS {
        let case = source_case(false);
        let next = NewVersion { expected_version: 1, document: source_document() };
        case.service.add_factor_source_version(case.source, next).expect("versão 2");
        if row.withdrawn {
            case.service
                .withdraw_factor_source(case.source, "Fonte superada pelo estudo local.")
                .expect("retira");
        }
        let other = CreateSource {
            scope: Scope::Organization,
            appraisal_id: None,
            document: source_document(),
        };
        let intact = case.service.create_factor_source(other).expect("outra fonte").id;
        tamper_source(&case, row);

        let listed = case.service.list_factor_sources().expect("a lista sobrevive");
        assert_eq!(listed.len(), 2);
        let verified: Vec<Uuid> =
            listed.iter().filter_map(SourceListItem::verified).map(|source| source.id).collect();
        assert_eq!(verified, [intact]);
        let incident = listed.iter().find(|item| item.verified().is_none()).expect("incidente");
        let SourceListItem::IntegrityIncident { id, version, reason } = incident else {
            unreachable!("item não conferido é incidente")
        };
        assert_eq!((*id, *version), (case.source, 2));
        assert!(reason.contains("selo"), "motivo: {reason}");
        assert_incident_wire(
            incident,
            &["id", "kind", "reason", "version"],
            &["adulterado", "DEMO", "scope", "Fonte superada"],
        );
    }
}

// Juízos da amostra (F4) e memória de fatores (F5), fatia 5 da #851.

const REASON: &str = "Revisão individual da observação contra o anúncio original arquivado.";

/// Caso de fatores com um comando F4 confirmado (um recibo e um ato) e o comando gravado.
struct JudgedCase {
    _dir: TempDir,
    service: Service,
    appraisal: Appraisal,
    command: Value,
}

fn judged_case() -> JudgedCase {
    let (dir, service, case, _) = factor_case::library_case_with(|document| {
        factor_case::grow(document, 6, "FA-OUT");
        for element in &mut document.sample {
            element.values.insert("price".into(), 100.0);
        }
        document.sample[5].values.insert("price".into(), 200.0);
    });
    service
        .save_local_profile(aimob_core::LocalProfileInput {
            evaluator_name: "Avaliadora DEMO".into(),
            professional_registration: "CREA-DEMO 123".into(),
            office_name: "Escritório DEMO".into(),
            city: "Cidade DEMO".into(),
        })
        .expect("perfil");
    let selection = serde_json::from_value(json!({
        "contract": sanitation_preview::contract(), "criterion": sanitation_preview::criterion_ref()
    }))
    .expect("seleção da prévia");
    let execution =
        service.run_factor_sanitation_preview(case.id, case.revision, selection).expect("prévia");
    let preview = service.frozen_calculation(execution.id).expect("prévia").recognized.into_wire();
    let round = &preview["preview"]["rounds"][0];
    let professional = service.factor_professional_declaration().expect("declaração");
    let evidence = &case.document.evidence[0];
    let command = json!({
        "contract": sample_judgments::contract(), "idempotencyKey": Uuid::new_v4(),
        "subjectId": case.document.subjects[0].id,
        "expectedHead": {"revision": case.revision, "documentHash": case.document_hash},
        "professional": {"credentialId": professional.credential_id,
            "credentialHash": professional.credential_hash},
        "kind": "apply_prefix",
        "cursor": {"preview": {
            "executionId": execution.id, "inputHash": execution.input_hash,
            "snapshotHash": execution.snapshot_hash, "resultHash": execution.result_hash,
            "sanitationPreviewContract": preview["sanitation_preview_contract"],
            "criterionRef": preview["criterion_ref"],
            "initialStateHash": preview["preview"]["initialStateHash"]},
            "continuedFrom": null, "confirmedPrefixCount": 0},
        "decisions": [{"roundIndex": round["index"], "elementId": round["candidate"]["elementId"],
            "inputStateHash": round["inputStateHash"], "outputStateHash": round["outputStateHash"],
            "basis": {"kind": "observation_review", "evidenceRefs": [
                {"evidenceId": evidence.id, "sha256": evidence.artifact.sha256}]},
            "justification": REASON}],
    });
    let outcome =
        service.confirm_factor_sample_judgments(case.id, command.clone()).expect("comando F4");
    JudgedCase { _dir: dir, service, appraisal: outcome.appraisal, command }
}

fn mean_selection() -> aimob_core::factor_mean_interval::Selection {
    serde_json::from_value(
        json!({"contract": mean_interval::contract(), "familyRef": mean_interval::family_ref()}),
    )
    .expect("seleção do IC80")
}

/// Uma leitura pública sobre o caso julgado.
struct JudgedRead {
    name: &'static str,
    run: fn(&JudgedCase) -> Result<()>,
}

const REPLAY: JudgedRead = JudgedRead {
    name: "confirm_factor_sample_judgments repetindo a chave",
    run: |case| {
        let id = case.appraisal.id;
        case.service.confirm_factor_sample_judgments(id, case.command.clone()).map(drop)
    },
};
const LIST_ACTS: JudgedRead = JudgedRead {
    name: "list_factor_sample_acts",
    run: |case| case.service.list_factor_sample_acts(case.appraisal.id).map(drop),
};
/// O IC80 lê todos os recibos e atos do caso antes de preparar o cálculo.
const MEAN_INTERVAL: JudgedRead = JudgedRead {
    name: "run_factor_mean_interval",
    run: |case| {
        let (id, revision) = (case.appraisal.id, case.appraisal.revision);
        case.service.run_factor_mean_interval(id, revision, mean_selection()).map(drop)
    },
};

struct JudgedRow {
    table: &'static str,
    refused_by: &'static [JudgedRead],
}

const JUDGED_ROWS: &[JudgedRow] = &[
    JudgedRow { table: "factor_sample_receipts", refused_by: &[REPLAY, MEAN_INTERVAL] },
    JudgedRow { table: "factor_sample_acts", refused_by: &[REPLAY, LIST_ACTS, MEAN_INTERVAL] },
];

/// Altera o documento selado de todo recibo ou ato do caso sem tocar no selo. As tabelas são
/// imutáveis por gatilho; a adulteração de fora do aplicativo o remove antes.
fn tamper_judgment(case: &JudgedCase, table: &str) {
    tamper_judgment_to(case, table, "json_set(document, '$.adulterado', 1)");
}

/// Como [`tamper_judgment`], com a expressão SQL que substitui o documento.
fn tamper_judgment_to(case: &JudgedCase, table: &str, body: &str) {
    let conn = case.service.store().connection().expect("conexão");
    conn.execute_batch(&format!("DROP TRIGGER protect_{table}_update"))
        .expect("derruba a trigger de imutabilidade");
    let sql = format!("UPDATE {table} SET document = {body} WHERE appraisal_id = ?1");
    let changed = conn.execute(&sql, [case.appraisal.id.to_string()]).expect("adultera");
    assert!(changed > 0, "nada adulterado em {table}");
}

#[test]
fn every_read_of_a_tampered_sample_judgment_is_refused() {
    for row in JUDGED_ROWS {
        for read in row.refused_by {
            // O caso íntegro não acusa adulteração; pode recusar por outra regra do domínio.
            let intact = judged_case();
            let outcome = (read.run)(&intact);
            assert!(
                !matches!(outcome, Err(CoreError::Integrity(_))),
                "{} acusou adulteração no caso íntegro: {outcome:?}",
                read.name,
            );
            let tampered = judged_case();
            tamper_judgment(&tampered, row.table);
            let outcome = (read.run)(&tampered);
            assert!(
                matches!(outcome, Err(CoreError::Integrity(_))),
                "{} deveria recusar {} adulterado, veio {outcome:?}",
                read.name,
                row.table,
            );
        }
    }
}

/// Caso de fatores com uma memória F5 produzida e o comando que a produziu.
struct MemoryCase {
    _dir: TempDir,
    service: Service,
    appraisal: Appraisal,
    command: aimob_core::factor_documents::Command,
    memory: Uuid,
}

fn memory_case() -> MemoryCase {
    let (dir, service, case, _) = factor_case::library_case_with(|document| {
        factor_case::grow(document, 6, "FA-DOC");
        for (index, element) in document.sample.iter_mut().enumerate() {
            element.values.insert("price".into(), 100.0 + 7.0 * index as f64);
        }
    });
    let execution =
        service.run_factor_mean_interval(case.id, case.revision, mean_selection()).expect("IC80");
    let command = aimob_core::factor_documents::Command {
        execution_id: execution.id,
        subject_id: case.document.subjects[0].id,
        idempotency_key: "memória".into(),
    };
    let memory = service.generate_factor_document(command.clone()).expect("memória").id;
    MemoryCase { _dir: dir, service, appraisal: case, command, memory }
}

/// Uma leitura pública da memória, com o nome que aparece na falha.
type MemoryRead = (&'static str, fn(&MemoryCase) -> Result<()>);

/// Leituras de uma memória; a lista não recusa, mostra a divergente como incidente (ver o teste).
const MEMORY_READS: &[MemoryRead] = &[
    ("read_factor_document_docx", |case| {
        case.service.read_factor_document_docx(case.memory).map(drop)
    }),
    ("factor_document_readiness", |case| {
        case.service.factor_document_readiness(case.memory).map(drop)
    }),
    ("generate_factor_document repetindo a chave", |case| {
        case.service.generate_factor_document(case.command.clone()).map(drop)
    }),
];

/// Troca `column` da memória pela expressão SQL `value`, sem tocar no selo.
fn tamper_memory(case: &MemoryCase, column: &str, value: &str) {
    let conn = case.service.store().connection().expect("conexão");
    conn.execute_batch("DROP TRIGGER protect_factor_documents_update")
        .expect("derruba a trigger de imutabilidade");
    let sql = format!("UPDATE factor_documents SET {column} = {value} WHERE id = ?1");
    assert_eq!(conn.execute(&sql, [case.memory.to_string()]).expect("adultera"), 1);
}

const TAMPERED_ASSEMBLY: &str = "json_set(assembly, '$.adulterado', 1)";

#[test]
fn every_read_of_a_tampered_factor_memory_is_refused() {
    for (name, read) in MEMORY_READS {
        let tampered = memory_case();
        read(&tampered).unwrap_or_else(|error| panic!("{name} lê a memória íntegra: {error:?}"));
        tamper_memory(&tampered, "assembly", TAMPERED_ASSEMBLY);
        let outcome = read(&tampered);
        assert!(
            matches!(outcome, Err(CoreError::Integrity(_))),
            "{name} deveria recusar a memória adulterada, veio {outcome:?}",
        );
    }
}

/// A divergência de uma memória, da montagem, do artefato ou da execução que ela transcreve, não
/// derruba a lista (#132).
#[test]
fn listing_shows_a_tampered_factor_memory_as_an_incident_and_keeps_the_others() {
    let assembly = "Montagem da memória de fatores diverge do selo registrado.";
    let artifact = "Artefato registrado da memória de fatores ilegível.";
    let binding = "Memória de fatores diverge da execução congelada ou do artefato registrado.";
    let other_digest = format!("json_set(artifact, '$.sha256', '{}')", "0".repeat(64));
    let failed = "(SELECT id FROM executions WHERE status = 'failed')";
    for (column, value, expected) in [
        ("assembly", TAMPERED_ASSEMBLY, assembly),
        ("assembly", UNREADABLE[0], assembly),
        ("assembly", UNREADABLE[1], assembly),
        ("artifact", UNREADABLE[0], artifact),
        ("artifact", UNREADABLE[1], artifact),
        ("artifact", other_digest.as_str(), binding),
        // Execução que falhou não tem cálculo congelado: a memória não pode ter saído dela.
        (
            "execution_id",
            failed,
            "A execução da memória não confere com o registro. \
             Selecione resultado concluído desta avaliação.",
        ),
    ] {
        let case = memory_case();
        let mut other = case.command.clone();
        other.idempotency_key = "outra".into();
        let sound = case.service.generate_factor_document(other).expect("outra memória").id;
        if column == "execution_id" {
            insert_failed_execution(&case);
        }
        tamper_memory(&case, column, value);

        let listed =
            case.service.list_factor_documents(case.appraisal.id).expect("a lista sobrevive");
        let (verified, incidents) = split(&listed, |document| document.id);
        assert_eq!(verified, [sound], "{column} = {value}");
        assert_eq!(incidents, [(case.memory, expected)], "{column} = {value}");
        let incident = listed.iter().find(|item| item.verified().is_none()).expect("incidente");
        assert_incident_wire(
            incident,
            &["id", "kind", "reason"],
            &["adulterado", "assemblyHash", "executionId", "sha256"],
        );
    }
}

/// Grava ao lado da execução da memória uma que falhou, sem resultado.
fn insert_failed_execution(case: &MemoryCase) {
    let inserted = case
        .service
        .store()
        .connection()
        .expect("conexão")
        .execute(
            "INSERT INTO executions (
                id, appraisal_id, revision, method, input, snapshot, input_hash, snapshot_hash,
                engine_version, status, result, result_hash, error, created_at, completed_at
            )
            SELECT ?1, appraisal_id, revision, method, input, snapshot, input_hash, snapshot_hash,
                   engine_version, 'failed', NULL, NULL, 'falhou', created_at, completed_at
            FROM executions WHERE id = ?2",
            [Uuid::new_v4().to_string(), case.command.execution_id.to_string()],
        )
        .expect("grava a execução que falhou");
    assert_eq!(inserted, 1);
}

// Corpo ilegível (#132): o que não é JSON diverge do selo como qualquer outra adulteração. A
// lista mostra o incidente e abrir o registro recusa por integridade.

#[test]
fn an_unreadable_execution_body_is_a_divergence() {
    for body in UNREADABLE {
        let case = case(ExecutionMethod::Regression);
        let result = tamper_to(&case, "result", body);
        let listed = case.service.list_executions(case.appraisal.id).expect("a lista sobrevive");
        let (verified, incidents) = split(&listed, |execution| execution.id);
        assert_eq!(verified, [case.source]);
        assert_eq!(incidents, [(result, "O resultado não corresponde ao hash da execução.")]);
        let opened = case.service.get_execution(result);
        assert!(matches!(opened, Err(CoreError::Integrity(_))), "veio {opened:?}");
        for column in ["input", "snapshot"] {
            let frozen = case.service.frozen_calculation(tamper_to(&case, column, body));
            assert!(matches!(frozen, Err(CoreError::Integrity(_))), "{column}: {frozen:?}");
        }
    }
}

#[test]
fn an_unreadable_appraisal_document_is_a_divergence() {
    for body in UNREADABLE {
        let case = revised_case();
        tamper_appraisal_to(&case, AppraisalBody::Revision(1), body);
        let history = case.service.list_appraisal_history(case.appraisal.id).expect("o histórico");
        let sound: Vec<bool> = history.iter().map(|item| item.verified().is_some()).collect();
        assert_eq!(sound, [true, false]);

        tamper_appraisal_to(&case, AppraisalBody::Current, body);
        let listed = case.service.list_appraisals().expect("a lista sobrevive");
        assert_eq!(listed.len(), 1);
        assert!(listed[0].verified().is_none());
        let opened = case.service.get_appraisal(case.appraisal.id);
        assert!(matches!(opened, Err(CoreError::Integrity(_))), "veio {opened:?}");
    }
}

#[test]
fn an_unreadable_professional_act_is_a_divergence() {
    for body in UNREADABLE {
        let case = case(ExecutionMethod::Regression);
        let review = act(&case, "framing_reviews");
        let unreadable = tamper_act_to(&case, "framing_reviews", review, body);
        let listed = case.service.list_framing_reviews(case.appraisal.id).expect("a lista");
        let (verified, incidents) = split(&listed, |review| review.id);
        assert_eq!((verified, incidents[0].0), (vec![review], unreadable));

        let decision = act(&case, "decisions");
        let unreadable = tamper_act_to(&case, "decisions", decision, body);
        let listed = case.service.list_decisions(case.appraisal.id).expect("a lista");
        let (verified, incidents) = split(&listed, |decision| decision.id);
        assert_eq!((verified, incidents[0].0), (vec![decision], unreadable));
    }
}

#[test]
fn an_unreadable_factor_source_body_is_a_divergence() {
    for row in SOURCE_ROWS {
        for body in UNREADABLE {
            let case = source_case(row.withdrawn);
            tamper_source_to(&case, row, body);
            let listed = case.service.list_factor_sources().expect("a lista sobrevive");
            assert_eq!(listed.len(), 1);
            assert!(listed[0].verified().is_none(), "{}", row.table);
            let opened = (ADD_FACTOR_SOURCE_VERSION.run)(&case);
            assert!(matches!(opened, Err(CoreError::Integrity(_))), "veio {opened:?}");
        }
    }
}

/// A lista dos atos da amostra continua recusada por inteiro; só a categoria da recusa é a da
/// divergência.
#[test]
fn an_unreadable_sample_judgment_is_a_divergence() {
    for row in JUDGED_ROWS {
        let case = judged_case();
        tamper_judgment_to(&case, row.table, UNREADABLE[0]);
        for read in row.refused_by {
            let outcome = (read.run)(&case);
            assert!(matches!(outcome, Err(CoreError::Integrity(_))), "{}: {outcome:?}", read.name);
        }
    }
}
