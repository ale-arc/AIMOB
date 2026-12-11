//! Leitura selada (ADR 0049, #851): corpo alterado no banco com o selo intacto é recusado por
//! toda leitura pública do serviço que lê aquele corpo.
//!
//! Cada linha da tabela adultera uma parte selada de um registro por SQL, sem tocar no hash, e
//! lista as leituras que precisam recusá-la. As fatias seguintes da #851 acrescentam linhas para
//! os demais donos.

use aimob_core::{
    AppraisalService, CoreError, Decision, DecisionInput, DecisionRepo, FramingReview,
    FramingReviewInput, FramingReviewRepo, LocalFsBlobStore, Result, SqliteStore,
    domain::Document,
    factor_sources::{CreateSource, NewVersion},
    model_behavior::{CoherenceVerdict, CoherenceVerdictKind},
    models::{Appraisal, ExecutionMethod},
    report_requirements::ReportModality,
    sealed_read::seal,
};
use aimob_engine::factors::source_contract::{Scope, SourceDocument};
use serde_json::json;
use tempfile::{TempDir, tempdir};
use uuid::Uuid;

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

/// Grava ao lado da execução de origem uma cópia em que `column` foi alterado e os selos não.
fn tamper(case: &Case, column: &str) -> Uuid {
    let id = Uuid::new_v4();
    let conn = case.service.store().connection().expect("conexão");
    let changed = |name: &str| {
        if name == column { format!("json_set({name}, '$.adulterado', 1)") } else { name.into() }
    };
    let sql = format!(
        "INSERT INTO executions (
            id, appraisal_id, revision, method, input, snapshot,
            input_hash, snapshot_hash, engine_version, status,
            result, result_hash, error, created_at, completed_at
        )
        SELECT ?1, appraisal_id, revision, method, {input}, {snapshot},
               input_hash, snapshot_hash, engine_version, status,
               {result}, result_hash, error, created_at, completed_at
        FROM executions WHERE id = ?2",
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
    /// Leituras que não leem a parte adulterada e por isso a deixam passar.
    passes: &'static [Read],
}

const ROWS: &[Row] = &[
    Row {
        method: ExecutionMethod::Regression,
        column: "result",
        refused_by: &[
            GET_EXECUTION,
            LIST_EXECUTIONS,
            FROZEN_CALCULATION,
            RESPONSE_CURVE,
            CONCLUSION_STATE,
        ],
        passes: &[],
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
    let conn = case.service.store().connection().expect("conexão");
    let id = case.appraisal.id.to_string();
    let changed = "json_set(document, '$.title', 'Adulterado')";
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
        refused_by: &[
            GET_APPRAISAL,
            LIST_APPRAISALS,
            APPRAISAL_CONCLUSION,
            UPDATE_APPRAISAL,
            RUN_METHOD,
        ],
        passes: &[HISTORY, DOSSIER_REVISION_2, EXECUTION_OF_REVISION_1],
    },
    AppraisalRow {
        body: AppraisalBody::Revision(1),
        refused_by: &[
            HISTORY,
            DOSSIER_REVISION_1,
            EXECUTION_OF_REVISION_1,
            EXECUTIONS_OF_REVISION_1,
        ],
        passes: &[GET_APPRAISAL, LIST_APPRAISALS, DOSSIER_REVISION_2],
    },
    AppraisalRow {
        body: AppraisalBody::Revision(2),
        refused_by: &[HISTORY, DOSSIER_REVISION_2],
        passes: &[GET_APPRAISAL, DOSSIER_REVISION_1, EXECUTION_OF_REVISION_1],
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
    let id = Uuid::new_v4();
    let sql = format!(
        "INSERT INTO {table} (
            id, appraisal_id, execution_id, subject_id, document, document_hash, created_at
        )
        SELECT ?1, appraisal_id, execution_id, subject_id,
               json_set(document, '$.adulterado', 1), document_hash, created_at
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
/// A cópia de um enquadramento como rascunho lê a origem na lista selada.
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
}

const ACT_ROWS: &[ActRow] = &[
    ActRow {
        table: "framing_reviews",
        refused_by: &[LIST_FRAMING_REVIEWS, FRAMING_COPY, DECISION_ON_FRAMING, CONCLUSION_STATE],
    },
    ActRow {
        table: "decisions",
        refused_by: &[LIST_DECISIONS, REPORT_READINESS, CONCLUSION_STATE],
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
        // A cópia adulterada fica ao lado do ato íntegro: a lista inteira é recusada.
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
    }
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

const LIST_FACTOR_SOURCES: SourceRead = SourceRead {
    name: "list_factor_sources",
    run: |case| case.service.list_factor_sources().map(drop),
};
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
];

const SOURCE_READS: &[SourceRead] =
    &[LIST_FACTOR_SOURCES, ADD_FACTOR_SOURCE_VERSION, WITHDRAW_FACTOR_SOURCE];

/// Altera `field` do corpo gravado da fonte sem tocar no selo, nem o do JSON nem o da coluna.
/// A trigger de imutabilidade cai antes: a adulteração vem de fora do aplicativo.
fn tamper_source(case: &SourceCase, row: &SourceRow) {
    let conn = case.service.store().connection().expect("conexão");
    conn.execute_batch(&format!("DROP TRIGGER protect_{}_update", row.table))
        .expect("derruba a trigger de imutabilidade");
    let sql = format!(
        "UPDATE {table} SET {column} = json_set({column}, '{field}', 'adulterado')
         WHERE source_id = ?1",
        table = row.table,
        column = row.column,
        field = row.field,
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
