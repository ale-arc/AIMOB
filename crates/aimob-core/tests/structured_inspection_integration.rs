//! Vistoria e caracterização estruturadas (#712): escopo, vistoriador, situação paradigma,
//! roteiro de caracterização, origem dos valores e compatibilidade com revisões antigas.

use aimob_core::{
    AppraisalService, AttachEvidenceInput, CoreError, LocalFsBlobStore, SqliteStore,
    domain::Document, dossier,
};
use aimob_engine::canonical::canonical_hash;
use serde_json::{Value, json};
use tempfile::tempdir;
use uuid::Uuid;

const SUBJECT: &str = "3f1e8f43-2a0c-4f0e-9d7e-5b1f7c1a2b3c";
const EVIDENCE: &str = "9a8b7c6d-5e4f-4a3b-8c2d-1e0f9a8b7c6d";
const SHA: &str = "0000000000000000000000000000000000000000000000000000000000000000";

fn subject_id() -> Uuid {
    SUBJECT.parse().expect("uuid")
}

/// Revision recorded in the format that predates #712 (no scope, inspector, paradigm or guide).
fn legacy_document() -> Value {
    json!({
        "title": "Apartamento de referência",
        "purpose": "Determinação de valor de mercado",
        "objective": "Avaliação de imóvel urbano",
        "baseDate": "2026-11-21",
        "dependent": {"key": "unit_price", "label": "Valor unitário", "unit": "R$/m²", "representation": "quantitative"},
        "variables": [{"key": "area", "label": "Área privativa", "unit": "m²", "representation": "quantitative"}],
        "subjects": [{
            "id": SUBJECT,
            "designation": "Apartamento 302",
            "values": {"area": 87.5},
            "dossier": {
                "characterization": {
                    "address": "Rua A, 10",
                    "registration": "Matrícula 1",
                    "documentaryDescription": "Apartamento residencial.",
                    "physicalDescription": "Três quartos.",
                    "occupation": "Ocupado"
                },
                "inspection": {
                    "status": "performed",
                    "performedAt": "2026-11-18",
                    "responsible": "Ana Mendes",
                    "reason": "",
                    "limitations": "Sem acesso à cobertura.",
                    "evidenceIds": [EVIDENCE]
                },
                "assumptions": "Regularidade dominial presumida.",
                "limitations": "Vistoria visual."
            }
        }],
        "sample": [],
        "independentVariables": ["area"],
        "transformations": {"area": "identity"},
        "dependentTransformation": "identity",
        "confidenceLevel": 0.8,
        "factors": null,
        "evidence": [{
            "id": EVIDENCE,
            "appraisalId": "11111111-2222-4333-8444-555555555555",
            "subjectIds": [SUBJECT],
            "createdRevision": 1,
            "originalName": "fachada.png",
            "origin": "Vistoria",
            "recordedAt": "2026-11-18T10:00:00Z",
            "artifact": {"path": "blobs/x", "sha256": SHA, "mediaType": "image/png", "sizeBytes": 10}
        }]
    })
}

fn with_dossier(patch: impl FnOnce(&mut Value)) -> Document {
    let mut value = legacy_document();
    patch(&mut value["subjects"][0]["dossier"]);
    serde_json::from_value(value).expect("document shape")
}

fn invalid_message(document: &Document) -> String {
    match document.validate() {
        Err(CoreError::Invalid(message)) => message,
        other => panic!("esperava recusa, obteve {other:?}"),
    }
}

fn pending(document: &Document) -> Vec<String> {
    let projection = dossier::projection(document, subject_id()).expect("projection");
    serde_json::from_value(projection["pending"].clone()).expect("pending list")
}

fn agreement() -> Value {
    json!({"party": "Banco Contratante S.A.", "agreedAt": "2026-11-10", "terms": "Avaliar o imóvel como concluído conforme projeto aprovado."})
}

fn paradigm(agreement: Option<Value>) -> Value {
    let mut value = json!({
        "kind": "hypothetical",
        "hypotheses": [{"variableKey": "area", "hypothesis": "Área do projeto aprovado."}],
        "justification": "Imóvel em construção; o valor é pedido na condição de concluído."
    });
    if let Some(agreement) = agreement {
        value["agreement"] = agreement;
    }
    value
}

#[test]
fn revisao_antiga_abre_valida_e_mantem_o_hash() {
    let legacy = legacy_document();
    let document: Document = serde_json::from_value(legacy.clone()).expect("legacy shape");
    document.validate().expect("legacy revision still validates");
    let reserialized = serde_json::to_value(&document).expect("serialize");
    assert_eq!(reserialized, legacy);
    assert_eq!(canonical_hash(&reserialized).ok(), canonical_hash(&legacy).ok());
}

#[test]
fn vistoria_parcial_exige_acesso_justificativa_e_fontes() {
    let partial = |scope: Value| with_dossier(|d| d["inspection"]["scope"] = scope);
    let full_scope = json!({"kind": "partial", "access": ["common_areas", "other_unit"],
        "interiorJustification": "Morador recusou acesso ao interior.",
        "alternativeSources": "Planta do condomínio e unidade 202, de mesma tipologia."});
    partial(full_scope.clone()).validate().expect("partial scope complete");

    let mut no_access = full_scope.clone();
    no_access["access"] = json!([]);
    assert!(invalid_message(&partial(no_access)).contains("forma de acesso"));
    let mut no_justification = full_scope.clone();
    no_justification["interiorJustification"] = json!("  ");
    assert!(
        invalid_message(&partial(no_justification))
            .contains("justificativa da falta de acesso interno")
    );
    let mut no_sources = full_scope.clone();
    no_sources["alternativeSources"] = json!("");
    assert!(invalid_message(&partial(no_sources)).contains("fontes alternativas"));

    let full_with_access = json!({"kind": "full", "access": ["exterior"]});
    assert!(invalid_message(&partial(full_with_access)).contains("Vistoria completa"));
    partial(json!({"kind": "full"})).validate().expect("full scope");
}

#[test]
fn vistoria_nao_realizada_nao_tem_escopo_nem_vistoriador() {
    let document = with_dossier(|d| {
        d["inspection"] = json!({"status": "not_performed", "responsible": "Ana Mendes",
            "reason": "Proprietário não autorizou o acesso ao imóvel.", "limitations": "Sem vistoria.",
            "evidenceIds": [], "scope": {"kind": "full"}});
    });
    assert!(invalid_message(&document).contains("não declara escopo"));
}

#[test]
fn vistoriador_distinto_do_responsavel_tecnico_exige_identificacao() {
    let anonymous =
        with_dossier(|d| d["inspection"]["inspector"] = json!({"responsibleTechnician": false}));
    assert!(invalid_message(&anonymous).contains("identificação do vistoriador"));

    let delegated = with_dossier(|d| {
        d["inspection"]["inspector"] = json!({"responsibleTechnician": false, "name": "Bruno Lima", "registration": "CREA 1234"});
    });
    delegated.validate().expect("identified inspector");
    let projection = dossier::projection(&delegated, subject_id()).expect("projection");
    assert_eq!(projection["inspectionParties"]["recordedBy"], "Ana Mendes");
    assert_eq!(projection["inspectionParties"]["inspector"], "Bruno Lima (CREA 1234)");
    assert_eq!(projection["inspectionParties"]["inspectorIsResponsibleTechnician"], false);

    let technician =
        with_dossier(|d| d["inspection"]["inspector"] = json!({"responsibleTechnician": true}));
    technician.validate().expect("technician inspected");
}

#[test]
fn situacao_paradigma_exige_tipo_justificativa_e_acordo_completo() {
    let without_kind: Result<Document, _> = serde_json::from_value({
        let mut value = legacy_document();
        let mut declaration = paradigm(None);
        declaration.as_object_mut().expect("object").remove("kind");
        value["subjects"][0]["dossier"]["paradigm"] = declaration;
        value
    });
    assert!(without_kind.is_err(), "tipo do paradigma é obrigatório");

    let short = with_dossier(|d| {
        let mut declaration = paradigm(Some(agreement()));
        declaration["justification"] = json!("abc      \n          def      ghi");
        d["paradigm"] = declaration;
    });
    assert!(invalid_message(&short).contains("justificativa profissional"));

    for (field, message) in [("party", "parte"), ("agreedAt", "data"), ("terms", "termos")] {
        let mut partial = agreement();
        partial[field] = json!(" ");
        let document = with_dossier(|d| d["paradigm"] = paradigm(Some(partial)));
        assert!(invalid_message(&document).contains(message), "campo {field}");
    }

    let unknown = with_dossier(|d| {
        let mut declaration = paradigm(Some(agreement()));
        declaration["hypotheses"] = json!([{"variableKey": "rooms", "hypothesis": "Três."}]);
        d["paradigm"] = declaration;
    });
    assert!(invalid_message(&unknown).contains("variável inexistente"));

    let agreed = with_dossier(|d| d["paradigm"] = paradigm(Some(agreement())));
    agreed.validate().expect("paradigm with agreement");
    assert!(!pending(&agreed).iter().any(|p| p == "Acordo da situação paradigma não registrado"));

    let unagreed = with_dossier(|d| d["paradigm"] = paradigm(None));
    unagreed.validate().expect("agreement pending does not block saving");
    assert!(pending(&unagreed).iter().any(|p| p == "Acordo da situação paradigma não registrado"));
}

#[test]
fn vistoria_nao_realizada_sem_paradigma_e_pendencia_que_nao_bloqueia() {
    let not_performed = json!({"status": "not_performed", "responsible": "Ana Mendes",
        "reason": "Proprietário não autorizou o acesso ao imóvel.", "limitations": "Sem vistoria.",
        "evidenceIds": []});
    let alone = with_dossier(|d| d["inspection"] = not_performed.clone());
    alone.validate().expect("pending does not block saving");
    assert!(
        pending(&alone)
            .iter()
            .any(|p| p == "Vistoria não realizada sem situação paradigma declarada")
    );

    let declared = with_dossier(|d| {
        d["inspection"] = not_performed.clone();
        d["paradigm"] = paradigm(Some(agreement()));
    });
    assert!(!pending(&declared).iter().any(|p| p.starts_with("Vistoria não realizada")));
}

#[test]
fn roteiro_aceita_texto_ou_nao_se_aplica_e_lista_secoes_vazias() {
    let legacy: Document = serde_json::from_value(legacy_document()).expect("legacy");
    assert!(pending(&legacy).iter().any(|p| p == "Caracterização incompleta: região"));

    let filled = with_dossier(|d| {
        d["characterization"]["sections"] = json!({
            "region": {"text": "Bairro residencial consolidado."},
            "legislation": {"notApplicableReason": "Sem restrição urbanística além do zoneamento."},
            "land": {"notApplicableReason": "   "}
        });
    });
    filled.validate().expect("sections");
    let list = pending(&filled);
    assert!(!list.iter().any(|p| p == "Caracterização incompleta: região"));
    assert!(!list.iter().any(|p| p == "Caracterização incompleta: legislação e restrições"));
    assert!(
        list.iter().any(|p| p == "Caracterização incompleta: terreno"),
        "motivo em branco não conta"
    );

    let both = with_dossier(|d| {
        d["characterization"]["sections"] =
            json!({"region": {"text": "Texto.", "notApplicableReason": "Motivo."}});
    });
    assert!(invalid_message(&both).contains("não ambos"));
}

#[test]
fn origem_hipotese_do_paradigma_exige_paradigma_declarado() {
    let orphan = with_dossier(|d| {
        d["characterization"]["valueOrigins"] = json!({"area": "paradigm_hypothesis"})
    });
    assert!(invalid_message(&orphan).contains("exige situação paradigma declarada"));
    let unknown =
        with_dossier(|d| d["characterization"]["valueOrigins"] = json!({"rooms": "document"}));
    assert!(invalid_message(&unknown).contains("variável inexistente"));
    let declared = with_dossier(|d| {
        d["characterization"]["valueOrigins"] = json!({"area": "paradigm_hypothesis"});
        d["paradigm"] = paradigm(None);
    });
    declared.validate().expect("paradigm origin with declaration");
}

#[test]
fn nao_realizada_nao_vira_realizada_reaproveitando_registro() {
    let dir = tempdir().expect("tempdir");
    let service = AppraisalService::new(
        SqliteStore::open_in_memory().expect("sqlite"),
        LocalFsBlobStore::new(dir.path().join("blobs")).expect("blobs"),
    );
    let mut initial = legacy_document();
    initial["evidence"] = json!([]);
    initial["subjects"][0]["dossier"].as_object_mut().expect("dossier").remove("inspection");
    let created = service
        .create_appraisal(serde_json::from_value(initial).expect("document"))
        .expect("create");
    let attach = |revision: i32, name: &str| {
        service
            .attach_evidence(
                created.id,
                AttachEvidenceInput {
                    expected_revision: revision,
                    subject_ids: vec![subject_id()],
                    origin: "Registro do caso".into(),
                    original_name: name.into(),
                    media_type: "image/png".into(),
                    bytes: [b"\x89PNG\r\n\x1a\n".as_slice(), name.as_bytes()].concat(),
                },
            )
            .expect("attach")
    };
    let refusal = attach(1, "recusa.png");
    let mut document = created.document.clone();
    document.evidence.push(refusal.clone());
    let reason = "Proprietário não autorizou o acesso ao imóvel.";
    let limitation = "Caracterização física apenas documental.";
    document.subjects[0].dossier.as_mut().expect("dossier").inspection = Some(
        serde_json::from_value(json!({"status": "not_performed", "responsible": "Ana Mendes",
            "reason": reason, "limitations": limitation, "evidenceIds": [refusal.id]}))
        .expect("inspection"),
    );
    let second = service
        .update_appraisal(created.id, 1, document.clone(), "Registro de vistoria não realizada.")
        .expect("not performed saved");

    let performed = |evidence: Vec<Uuid>, reason: &str, limitations: &str| {
        let mut next = second.document.clone();
        next.subjects[0].dossier.as_mut().expect("dossier").inspection = Some(
            serde_json::from_value(json!({"status": "performed", "performedAt": "2026-11-25",
                "responsible": "Ana Mendes", "reason": reason, "limitations": limitations,
                "evidenceIds": evidence}))
            .expect("inspection"),
        );
        next
    };
    let reused = service.update_appraisal(
        created.id,
        2,
        performed(vec![refusal.id], "", "Sem acesso à cobertura."),
        "Tentativa de converter o registro.",
    );
    assert!(matches!(reused, Err(CoreError::Invalid(m)) if m.contains("novas evidências")));

    let visit = attach(2, "visita.png");
    let mut with_visit = performed(vec![visit.id], "", limitation);
    with_visit.evidence.push(visit.clone());
    let copied = service.update_appraisal(created.id, 2, with_visit, "Reaproveita a limitação.");
    assert!(matches!(copied, Err(CoreError::Invalid(m)) if m.contains("não reaproveita")));

    let mut genuine = performed(vec![visit.id], "", "Sem acesso à cobertura técnica.");
    genuine.evidence.push(visit);
    service
        .update_appraisal(created.id, 2, genuine, "Vistoria efetivamente realizada.")
        .expect("new visit with its own date and evidence");
}
