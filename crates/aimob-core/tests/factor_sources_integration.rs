//! F1 (#707): versioned factor sources and the canonical preparation over the audited sample.
//!
//! The compiler tracers are the ones of the historical runtime (#671), adapted to the offline
//! document; the library tracers go through the service and SQLite.

use aimob_core::models::ExecutionMethod;
use aimob_core::models::ExecutionStatus;
use aimob_core::{
    AppraisalService, LocalFsBlobStore, SqliteStore,
    domain::Document,
    factor_preparation::prepare,
    factor_sources::{CreateSource, NewVersion},
    models::AttachEvidenceInput,
};
use aimob_engine::factors::source_contract::{
    ScientificQualification, Scope, SourceDocument, SourceVersion, assess_application,
};
use serde_json::{Value, json};
use tempfile::tempdir;
use uuid::Uuid;

const SUBJECT: &str = "12345678-1234-4234-8234-123456789abc";
const PNG_BYTES: &[u8] = b"\x89PNG\r\n\x1a\nfonte-de-fatores";

fn document_value() -> Value {
    json!({
        "title":"Preparação de fatores DEMO","purpose":"Estudo DEMO","objective":"Valor de mercado",
        "baseDate":"2026-10-06",
        "dependent":{"key":"price","label":"Preço observado","unit":"R$/m²"},
        "dependentCategory":"unit","baseVariable":"area",
        "variables":[
            {"key":"area","label":"Área","unit":"m²","representation":"quantitative"},
            {"key":"region","label":"Região","unit":"","representation":"text"},
            {"key":"typology","label":"Tipologia","unit":"","representation":"text"}
        ],
        "subjects":[{"id":SUBJECT,"designation":"Avaliando DEMO","values":{"area":10},
            "textValues":{"region":"DEMO","typology":"DEMO"}}],
        "sample":[
            {"id":"A","values":{"price":100,"area":10},"textValues":{"region":"DEMO","typology":"DEMO"},"dataNature":"offer","collectedAt":"2026-10-01","source":"Dado DEMO A"},
            {"id":"B","values":{"price":110,"area":10},"textValues":{"region":"DEMO","typology":"DEMO"},"dataNature":"transaction","collectedAt":"2026-10-01","source":"Dado DEMO B"},
            {"id":"C","values":{"price":120,"area":10},"textValues":{"region":"DEMO","typology":"DEMO"},"dataNature":"transaction","collectedAt":"2026-10-01","source":"Dado DEMO C"}
        ],
        "independentVariables":[],"transformations":{},"dependentTransformation":"identity","confidenceLevel":0.8,
        "factorPreparation":{"subjectId":SUBJECT,
            "reference":{"kind":"appraised_property","justification":"Usar a condição do avaliando real explicitamente cadastrado no caso DEMO."},
            "contextKeys":{"regionKey":"region","typologyKey":"typology"},
            "assignments":[
                {"elementId":"A","offer":{"value":1,"justification":"Oferta sem desconto presumido, conforme declaração explícita DEMO."},"factors":[]},
                {"elementId":"B","offer":{"value":1,"justification":"Transação efetiva sem componente de oferta, conforme declaração DEMO."},"factors":[]},
                {"elementId":"C","offer":{"value":1,"justification":"Transação efetiva sem componente de oferta, conforme declaração DEMO."},"factors":[]}
            ]}
    })
}

fn document() -> Document {
    serde_json::from_value(document_value()).expect("documento DEMO")
}

fn assignments(
    document: &mut Document,
) -> &mut Vec<aimob_engine::factors::source_contract::Assignment> {
    &mut document.factor_preparation.as_mut().expect("configuração").assignments
}

#[test]
fn the_factor_command_is_compiled_from_the_canonical_sample_and_not_another_price_list() {
    let document = document();
    let original = serde_json::to_value(&document).unwrap();
    let result = prepare(&document, &[]).unwrap().execute().unwrap().into_wire();
    assert_eq!(result["classification"], "source_preparation");
    assert_eq!(result["preparation"]["elements"][0]["observedValue"], 100.0);
    assert_eq!(result["preparation"]["elements"][1]["dataNature"], "transaction");
    assert_eq!(result["preparation"]["reference"]["id"], SUBJECT);
    assert_eq!(result["preparation"]["reference"]["kind"], "appraised_property");
    assert_eq!(result["preparation"]["priceBasis"]["category"]["kind"], "unit");
    assert_eq!(result["preparation"]["priceBasis"]["category"]["currencyUnit"], "R$");
    assert_eq!(serde_json::to_value(document).unwrap(), original);
    assert_eq!(result["eligibility"]["adoption"], false);
}

#[test]
fn assignments_for_an_element_outside_the_audited_sample_are_not_silently_discarded() {
    let mut document = document();
    let mut orphan = assignments(&mut document)[0].clone();
    orphan.element_id = "ORPHAN".into();
    assignments(&mut document).push(orphan);
    assert!(prepare(&document, &[]).is_err());
}

#[test]
fn an_active_comparable_requires_its_declared_nature_and_offer_instead_of_defaults() {
    let mut unknown = document();
    unknown.sample[0].data_nature = None;
    assert!(prepare(&unknown, &[]).is_err());
    let mut assessment = document();
    assessment.sample[0].data_nature = Some("assessment".into());
    assert!(prepare(&assessment, &[]).is_err());
    let mut missing_offer = document();
    assignments(&mut missing_offer).remove(0);
    assert!(prepare(&missing_offer, &[]).is_err());
    let mut silent_neutral = document();
    assignments(&mut silent_neutral)[0].offer.justification = " ".into();
    assert!(prepare(&silent_neutral, &[]).is_err());
}

#[test]
fn the_reference_reads_the_declared_paradigm_and_never_infers_it() {
    let mut paradigm = document_value();
    paradigm["subjects"][0]["dossier"] = json!({"characterization":{"address":"Rua DEMO, 1","registration":"Matrícula DEMO",
        "documentaryDescription":"Descrição documental DEMO","physicalDescription":"Descrição física DEMO",
        "occupation":"Desocupado"},"assumptions":"Pressupostos DEMO","limitations":"Limitações DEMO",
        "paradigm":{"kind":"hypothetical",
        "justification":"Avaliação do imóvel na hipótese de reforma concluída, pedida pelo contratante."}});
    let paradigm_document: Document = serde_json::from_value(paradigm).unwrap();
    // A declared paradigm cannot be passed off as the real property.
    assert!(prepare(&paradigm_document, &[]).is_err());
    let mut chosen = paradigm_document.clone();
    chosen.factor_preparation.as_mut().unwrap().reference.kind =
        aimob_engine::factors::source_contract::ReferenceKind::ParadigmSituation;
    let result = prepare(&chosen, &[]).unwrap().execute().unwrap().into_wire();
    let reference = &result["preparation"]["reference"];
    assert_eq!(reference["kind"], "paradigm_situation");
    assert_eq!(reference["id"], format!("{SUBJECT}:paradigm"));
    assert!(reference["designation"].as_str().unwrap().contains("hipotética"));
    // Without the declaration, the paradigm is refused: absence of record selects nothing.
    let mut undeclared = document();
    undeclared.factor_preparation.as_mut().unwrap().reference.kind =
        aimob_engine::factors::source_contract::ReferenceKind::ParadigmSituation;
    assert!(prepare(&undeclared, &[]).is_err());
}

#[test]
fn prices_and_bases_are_not_mixed_without_a_declared_category() {
    let mut undeclared = document();
    undeclared.dependent_category = None;
    assert!(prepare(&undeclared, &[]).is_err());
    let mut text_base = document();
    text_base.base_variable = Some("region".into());
    assert!(prepare(&text_base, &[]).is_err());
}

fn source_document(maximum: f64) -> SourceDocument {
    serde_json::from_value(json!({"title":"Fonte matemática DEMO","origin":"author_study","authorEntity":"DEMO",
        "methodology":"Exemplo matemático limitado","sampling":"Dados sintéticos declarados","calculations":"Sem qualificação científica",
        "composition":"additive_with_separate_offer",
        "applicationField":{"characteristics":[{"key":"area","minimum":0.5,"maximum":2.5,"inputField":{"kind":"numeric","unit":"m²","minimum":0.0,"maximum":maximum}}],
            "typologies":["DEMO"],"regions":["DEMO"],"validFrom":"2022-01-01","validUntil":"2028-12-31"},
        "ascertainedAt":"2022-01-01","reviewedAt":"2022-10-06","conditions":"Somente o domínio declarado","limitations":"DEMO sem parecer real","evidenceRefs":[]}))
    .unwrap()
}

fn source(maximum: f64) -> SourceVersion {
    let mut source = SourceVersion {
        source_id: Uuid::new_v4().to_string(),
        version: 1,
        scope: Scope::Organization,
        appraisal_id: None,
        document: source_document(maximum),
        evidence_snapshots: vec![],
        actor_id: "actor-DEMO".into(),
        recorded_at: "2026-10-06T15:00:00Z".into(),
        hash: String::new(),
        application: assess_application(&source_document(maximum), &[]),
        scientific_qualification: ScientificQualification::not_established(),
    };
    source.hash = source.publication_hash().unwrap();
    source
}

fn assign_source(document: &mut Document, source: &SourceVersion) {
    assignments(document)[0].factors = serde_json::from_value(json!([
        {"characteristicKey":"area","value":1.0,"sourceRef":{"sourceId":source.source_id,"version":source.version,"hash":source.hash}}
    ]))
    .unwrap();
}

fn reseal(source: &mut SourceVersion) {
    source.application = assess_application(&source.document, &source.evidence_snapshots);
    source.hash = source.publication_hash().unwrap();
}

#[test]
fn declared_source_domains_are_checked_against_the_reference_and_comparable() {
    let mut document = document();
    let valid = source(100.0);
    assign_source(&mut document, &valid);
    assert!(prepare(&document, &[valid]).is_ok());
    let outside = source(5.0);
    assign_source(&mut document, &outside);
    assert!(prepare(&document, &[outside]).is_err());
    let mut beyond_field = document.clone();
    let valid = source(100.0);
    assign_source(&mut beyond_field, &valid);
    assignments(&mut beyond_field)[0].factors[0].value = 3.0;
    assert!(prepare(&beyond_field, &[valid]).is_err(), "justificativa não amplia o campo");
}

#[test]
fn source_context_must_cover_both_reference_and_active_comparable_in_declared_text_fields() {
    let source = source(100.0);
    let mut supported = document();
    assign_source(&mut supported, &source);
    assert!(prepare(&supported, std::slice::from_ref(&source)).is_ok());

    let mut outside_reference = supported.clone();
    outside_reference.subjects[0].text_values.insert("region".into(), "OUTSIDE".into());
    assert!(prepare(&outside_reference, std::slice::from_ref(&source)).is_err());

    let mut outside_comparable = supported.clone();
    outside_comparable.sample[0].text_values.insert("typology".into(), "OUTSIDE".into());
    assert!(prepare(&outside_comparable, std::slice::from_ref(&source)).is_err());

    let mut absent = supported.clone();
    absent.sample[0].text_values.remove("region");
    assert!(prepare(&absent, std::slice::from_ref(&source)).is_err());

    let mut wrong_dictionary = supported;
    wrong_dictionary.factor_preparation.as_mut().unwrap().context_keys.region_key = "area".into();
    assert!(prepare(&wrong_dictionary, &[source]).is_err());
}

#[test]
fn a_source_review_is_valid_on_its_four_year_civil_anniversary_but_not_the_next_day() {
    let source = source(100.0);
    let mut document = document();
    assign_source(&mut document, &source);
    let result =
        prepare(&document, std::slice::from_ref(&source)).unwrap().execute().unwrap().into_wire();
    assert_eq!(result["scientificQualification"]["status"], "not_established");
    assert_eq!(result["eligibility"]["adoption"], false);
    document.base_date = "2026-10-07".into();
    assert!(prepare(&document, &[source]).is_err());
}

#[test]
fn the_source_period_must_cover_collection_and_case_date_even_before_the_review_expires() {
    let mut boundary = source(100.0);
    boundary.document.application_field.valid_from = "2026-10-01".into();
    boundary.document.application_field.valid_until = "2026-10-06".into();
    reseal(&mut boundary);
    let mut supported = document();
    assign_source(&mut supported, &boundary);
    assert!(prepare(&supported, &[boundary]).is_ok());
    for (from, until) in
        [("2022-01-01", "2026-10-05"), ("2026-10-02", "2028-12-31"), ("", "2028-12-31")]
    {
        let mut source = source(100.0);
        source.document.application_field.valid_from = from.into();
        source.document.application_field.valid_until = until.into();
        reseal(&mut source);
        let mut document = document();
        assign_source(&mut document, &source);
        assert!(prepare(&document, &[source]).is_err(), "unsupported period {from}..{until}");
    }
}

#[test]
fn missing_or_future_ascertainment_cannot_sustain_the_current_source_application() {
    for ascertained_at in ["", "2026-10-07"] {
        let mut source = source(100.0);
        source.document.ascertained_at = ascertained_at.into();
        reseal(&mut source);
        let mut document = document();
        assign_source(&mut document, &source);
        assert!(
            prepare(&document, &[source]).is_err(),
            "unsupported ascertainment {ascertained_at}"
        );
    }
}

#[test]
fn excluded_data_and_their_historical_assignments_are_preserved_without_application() {
    let mut document = document();
    document.sample.push(
        serde_json::from_value(json!({"id":"D","values":{"area":10},"excluded":true,
        "justification":"Exclusão auditada por ausência do preço e da natureza, sem imputar dados."}))
        .unwrap(),
    );
    assignments(&mut document).push(
        serde_json::from_value(json!({
        "elementId":"D","offer":{"value":1,"justification":"Atribuição histórica preservada, sem aplicação ao excluído."},
        "factors":[{"characteristicKey":"area","value":1,"sourceRef":{"sourceId":"historical-source","version":99,"hash":"f".repeat(64)}}]
    }))
        .unwrap(),
    );
    let result = prepare(&document, &[]).unwrap().execute().unwrap().into_wire();
    let excluded = &result["preparation"]["elements"][3];
    assert_eq!(excluded["id"], "D");
    assert_eq!(excluded["observedValue"], Value::Null);
    assert_eq!(excluded["dataNature"], Value::Null);
    assert_eq!(excluded["assignment"]["factors"][0]["sourceRef"]["version"], 99);
}

// ---- Library through the service (SQLite) ----

type Service = AppraisalService<SqliteStore, LocalFsBlobStore>;

fn new_service() -> (tempfile::TempDir, Service) {
    let dir = tempdir().expect("tempdir");
    let store = SqliteStore::open_in_memory().expect("sqlite");
    let blobs = LocalFsBlobStore::new(dir.path().join("blobs")).expect("blobs");
    (dir, AppraisalService::new(store, blobs))
}

/// Case with one attached evidence, ready to cite it from a source.
fn case_with_evidence(service: &Service) -> (aimob_core::Appraisal, Uuid) {
    let mut document = document();
    document.factor_preparation = None;
    let created = service.create_appraisal(document).expect("caso");
    let evidence = service
        .attach_evidence(
            created.id,
            AttachEvidenceInput {
                expected_revision: created.revision,
                subject_ids: vec![Uuid::parse_str(SUBJECT).unwrap()],
                origin: "Relatório metodológico da fonte de fatores".into(),
                original_name: "estudo.png".into(),
                media_type: "image/png".into(),
                bytes: PNG_BYTES.to_vec(),
            },
        )
        .expect("evidência");
    let mut next = created.document.clone();
    next.evidence.push(evidence.clone());
    let updated = service
        .update_appraisal(created.id, created.revision, next, "Evidência da fonte confirmada.")
        .expect("revisão");
    (updated, evidence.id)
}

fn cited(document: SourceDocument, appraisal: Uuid, evidence: Uuid) -> SourceDocument {
    let mut document = document;
    document.evidence_refs = serde_json::from_value(
        json!([{"appraisalId": appraisal.to_string(), "evidenceId": evidence.to_string()}]),
    )
    .unwrap();
    document
}

fn use_source(
    service: &Service,
    case: &aimob_core::Appraisal,
    source: &SourceVersion,
) -> aimob_core::Appraisal {
    let mut next = case.document.clone();
    next.factor_preparation = document().factor_preparation;
    assign_source(&mut next, source);
    service
        .update_appraisal(case.id, case.revision, next, "Fonte aplicada ao comparável A.")
        .expect("configuração dos fatores")
}

#[test]
fn a_library_source_is_sealed_with_its_evidence_and_used_by_version_and_hash() {
    let (_dir, service) = new_service();
    let (case, evidence) = case_with_evidence(&service);
    let record = service
        .create_factor_source(CreateSource {
            scope: Scope::Organization,
            appraisal_id: None,
            document: cited(source_document(100.0), case.id, evidence),
        })
        .expect("fonte");
    let first = record.versions[0].clone();
    assert_eq!(first.version, 1);
    assert_eq!(first.evidence_snapshots[0]["id"], evidence.to_string());
    assert_eq!(serde_json::to_value(&first.application.state).unwrap(), "documented");
    assert_eq!(
        serde_json::to_value(&first.scientific_qualification.status).unwrap(),
        "not_established"
    );

    let case = use_source(&service, &case, &first);
    let execution =
        service.run_method(case.id, ExecutionMethod::Factors, case.revision).expect("execução");
    assert_eq!(execution.status, ExecutionStatus::Completed);
    let frozen =
        service.frozen_calculation(execution.id).expect("congelada").recognized.into_wire();
    assert_eq!(frozen["classification"], "source_preparation");
    assert_eq!(frozen["preparation"]["sourceVersions"][0]["hash"], first.hash);
    assert!(frozen["preparation"]["sourceVersions"][0]["document"]["evidenceRefs"][0].is_object());

    // A new version does not rewrite the first: the case keeps resolving version 1.
    let mut revised = cited(source_document(100.0), case.id, evidence);
    revised.limitations = "Revisão DEMO com limitações ampliadas.".into();
    let second = service
        .add_factor_source_version(
            record.id,
            NewVersion { expected_version: 1, document: revised.clone() },
        )
        .expect("versão 2");
    assert_eq!(second.version, 2);
    assert_ne!(second.hash, first.hash);
    let again =
        service.run_method(case.id, ExecutionMethod::Factors, case.revision).expect("reexecução");
    assert_eq!(
        service.frozen_calculation(again.id).unwrap().recognized.into_wire()["preparation"]["sourceVersions"]
            [0]["version"],
        1
    );
    // A stale author cannot publish over the current version.
    assert!(
        service
            .add_factor_source_version(
                record.id,
                NewVersion { expected_version: 1, document: revised }
            )
            .is_err()
    );
}

#[test]
fn a_withdrawn_source_keeps_its_history_but_refuses_new_use() {
    let (_dir, service) = new_service();
    let (case, evidence) = case_with_evidence(&service);
    let record = service
        .create_factor_source(CreateSource {
            scope: Scope::Organization,
            appraisal_id: None,
            document: cited(source_document(100.0), case.id, evidence),
        })
        .unwrap();
    let case = use_source(&service, &case, &record.versions[0]);
    let before = service
        .run_method(case.id, ExecutionMethod::Factors, case.revision)
        .expect("antes da retirada");
    assert!(service.withdraw_factor_source(record.id, "curta").is_err());
    let act = service
        .withdraw_factor_source(
            record.id,
            "Estudo superado por nova pesquisa de mercado da entidade.",
        )
        .expect("retirada");
    assert_eq!(act.source_id, record.id);
    assert!(service.withdraw_factor_source(record.id, "Segunda retirada da mesma fonte.").is_err());
    let error = service
        .run_method(case.id, ExecutionMethod::Factors, case.revision)
        .unwrap_err()
        .to_string();
    assert!(error.contains("retirada"), "{error}");
    assert!(
        service
            .add_factor_source_version(
                record.id,
                NewVersion { expected_version: 1, document: source_document(100.0) }
            )
            .is_err()
    );
    // The execution sealed before the withdrawal stays reproducible.
    assert!(service.frozen_calculation(before.id).is_ok());
    let listed = service.list_factor_sources().unwrap();
    let listed = listed[0].verified().expect("fonte conferida");
    assert!(listed.withdrawn() && listed.versions.len() == 1);
}

#[test]
fn a_case_study_belongs_to_its_case_and_cites_only_its_own_evidence() {
    let (_dir, service) = new_service();
    let (case, evidence) = case_with_evidence(&service);
    let (other, other_evidence) = case_with_evidence(&service);
    assert!(
        service
            .create_factor_source(CreateSource {
                scope: Scope::Case,
                appraisal_id: Some(case.id),
                document: cited(source_document(100.0), other.id, other_evidence),
            })
            .is_err(),
        "estudo do caso não cita evidência de outro caso"
    );
    assert!(
        service
            .create_factor_source(CreateSource {
                scope: Scope::Case,
                appraisal_id: None,
                document: source_document(100.0)
            })
            .is_err()
    );
    let study = service
        .create_factor_source(CreateSource {
            scope: Scope::Case,
            appraisal_id: Some(case.id),
            document: cited(source_document(100.0), case.id, evidence),
        })
        .expect("estudo do caso");
    let used_elsewhere = use_source(&service, &other, &study.versions[0]);
    let error = service
        .run_method(other.id, ExecutionMethod::Factors, used_elsewhere.revision)
        .unwrap_err()
        .to_string();
    assert!(error.contains("outro caso"), "{error}");
    let own = use_source(&service, &case, &study.versions[0]);
    assert_eq!(
        service.run_method(case.id, ExecutionMethod::Factors, own.revision).unwrap().status,
        ExecutionStatus::Completed
    );
}

#[test]
fn incomplete_declarations_stay_pending_and_impossible_dates_are_refused() {
    let (_dir, service) = new_service();
    let mut pending = source_document(100.0);
    pending.methodology = String::new();
    let record = service
        .create_factor_source(CreateSource {
            scope: Scope::Organization,
            appraisal_id: None,
            document: pending,
        })
        .expect("fonte pendente registrável");
    let assessment = &record.versions[0].application;
    assert_eq!(serde_json::to_value(&assessment.state).unwrap(), "pending");
    assert!(assessment.reasons.iter().any(|reason| reason.contains("metodologia")));
    let mut impossible = source_document(100.0);
    impossible.reviewed_at = "2023-02-30".into();
    assert!(
        service
            .create_factor_source(CreateSource {
                scope: Scope::Organization,
                appraisal_id: None,
                document: impossible
            })
            .is_err()
    );
}
