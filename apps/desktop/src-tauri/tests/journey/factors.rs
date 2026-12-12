//! Factor treatment through the desktop operations, for the wire fixtures of the factor commands:
//! the public F-A case of the core tests (`crates/aimob-core/tests/fixtures/factor-fa-public.json`)
//! with six comparables and one outlier, so the Chauvenet preview has a round to judge.
//!
//! Each command's arguments are written as the client sends them and deserialized from that same
//! JSON for the operation, so the fixture and the call cannot drift apart.

use crate::wire::WireFixtures;
use aimob_core::{
    Decision, LocalProfileInput, SealedListItem,
    decisions::DecisionInput,
    domain::Document,
    factor_documents::{AdoptionIntent, FactorDocument},
    factor_sources::{CreateSource, NewVersion, SourceListItem},
};
use aimob_desktop::{
    commands::{UploadEvidenceRequest, ops},
    state::DesktopState,
};
use aimob_engine::factors::{mean_interval, sample_judgments, sanitation_preview};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use std::path::Path;

const FIXTURE: &str =
    include_str!("../../../../../crates/aimob-core/tests/fixtures/factor-fa-public.json");
const REASON: &str = "Revisão individual da observação contra o anúncio original arquivado.";

fn arg<T: DeserializeOwned>(args: &Value, key: &str) -> T {
    serde_json::from_value(args[key].clone()).unwrap_or_else(|error| panic!("{key}: {error}"))
}

/// The same source with its first characteristic read as text: the public case only declares
/// numeric input fields, and `InputField` is tagged, so the probe cannot swap its `kind` alone.
fn with_text_field<T: Serialize + DeserializeOwned>(source: &T) -> T {
    /// JSON pointer to the first `inputField`.
    fn first_field(value: &Value, at: String) -> Option<String> {
        match value {
            Value::Object(fields) if fields.contains_key("inputField") => {
                Some(format!("{at}/inputField"))
            }
            Value::Object(fields) => {
                fields.iter().find_map(|(key, child)| first_field(child, format!("{at}/{key}")))
            }
            Value::Array(items) => items
                .iter()
                .enumerate()
                .find_map(|(index, child)| first_field(child, format!("{at}/{index}"))),
            _ => None,
        }
    }
    let mut value = serde_json::to_value(source).expect("fonte");
    let pointer = first_field(&value, String::new()).expect("campo de entrada");
    *value.pointer_mut(&pointer).expect("campo de entrada") =
        json!({ "kind": "text", "values": ["térreo", "cobertura"] });
    serde_json::from_value(value).expect("fonte com campo textual")
}

/// Six comparables at the same price and one far above them (as `with_outlier` in the core).
fn with_outlier(document: &mut Document) {
    let preparation = document.factor_preparation.as_mut().expect("preparação de fatores");
    for position in document.sample.len()..6 {
        let mut element = document.sample[0].clone();
        element.id = format!("FA-OUT-{position}");
        let mut assignment = preparation.assignments[0].clone();
        assignment.element_id = element.id.clone();
        document.sample.push(element);
        preparation.assignments.push(assignment);
    }
    for element in &mut document.sample {
        element.values.insert("price".into(), 100.0);
    }
    document.sample[5].values.insert("price".into(), 200.0);
}

pub async fn record(wire: &mut WireFixtures, dir: &Path) {
    let state = DesktopState::open_in_dir(dir.join("factor-data")).expect("estado de fatores");
    let fixture: Value = serde_json::from_str(FIXTURE).expect("fixture de fatores");
    let mut document: Document =
        serde_json::from_value(fixture["document"].clone()).expect("documento de fatores");
    with_outlier(&mut document);
    let mut preparation = document.factor_preparation.take().expect("preparação");
    ops::save_local_profile(
        &state,
        LocalProfileInput {
            evaluator_name: "Avaliadora DEMO".into(),
            professional_registration: "CREA-DEMO 123".into(),
            office_name: "Escritório DEMO".into(),
            city: "Cidade DEMO".into(),
        },
    )
    .await
    .expect("perfil");
    let created = ops::create_appraisal(&state, document).await.expect("caso de fatores");
    let appraisal_id = created.id.to_string();
    let evidence = ops::upload_evidence(
        &state,
        UploadEvidenceRequest {
            appraisal_id: appraisal_id.clone(),
            expected_revision: created.revision,
            subject_ids: vec![created.document.subjects[0].id.to_string()],
            origin: "Relatório metodológico DEMO da fonte de fatores".into(),
            original_name: "fonte.png".into(),
            media_type: "image/png".into(),
            bytes: Some(b"\x89PNG\r\n\x1a\nfonte-f2".to_vec()),
            file_path: None,
        },
    )
    .await
    .expect("evidência da fonte");
    let mut with_evidence = created.document.clone();
    with_evidence.evidence.push(evidence.clone());
    let case = ops::update_appraisal(
        &state,
        &appraisal_id,
        created.revision,
        with_evidence,
        "Evidência da fonte.",
    )
    .await
    .expect("revisão com evidência");

    // Library source citing the case evidence, a second version, and a withdrawn study.
    let mut source_document = fixture["sourceVersion"]["document"].clone();
    source_document["evidenceRefs"] =
        json!([{ "appraisalId": appraisal_id, "evidenceId": evidence.id }]);
    let args = json!({ "input": {
        "scope": "organization", "appraisalId": null, "document": source_document
    }});
    let source = ops::create_factor_source(&state, arg::<CreateSource>(&args, "input"))
        .await
        .expect("fonte de fatores");
    wire.command("create_factor_source", args, "factorSource");
    wire.record_probed("factorSource", &source);
    wire.add_variants("factorSource", &with_text_field(&source));

    let args =
        json!({ "id": source.id, "input": { "expectedVersion": 1, "document": source_document } });
    let version =
        ops::add_factor_source_version(&state, arg(&args, "id"), arg::<NewVersion>(&args, "input"))
            .await
            .expect("segunda versão da fonte");
    wire.command("add_factor_source_version", args, "factorSourceVersion");
    wire.record_probed("factorSourceVersion", &version);
    wire.add_variants("factorSourceVersion", &with_text_field(&version));

    let args = json!({ "input": {
        "scope": "case", "appraisalId": appraisal_id, "document": source_document
    }});
    let study = ops::create_factor_source(&state, arg::<CreateSource>(&args, "input"))
        .await
        .expect("estudo do caso");
    wire.add_variants("factorSource", &study);
    let args =
        json!({ "id": study.id, "justification": "Estudo substituído pela fonte da biblioteca." });
    let withdrawal =
        ops::withdraw_factor_source(&state, arg(&args, "id"), arg(&args, "justification"))
            .await
            .expect("retirada do estudo");
    wire.command("withdraw_factor_source", args, "factorSourceWithdrawal");
    wire.record_probed("factorSourceWithdrawal", &withdrawal);

    let sources = ops::list_factor_sources(&state).await.expect("fontes");
    wire.command("list_factor_sources", json!({}), "factorSources");
    wire.record_probed("factorSources", &sources);
    wire.add_variants("factorSources", &with_text_field(&sources));
    // The incident is the core's own item for a source with a divergent publication (#75).
    let divergent = SourceListItem::IntegrityIncident {
        id: study.id,
        version: 1,
        reason: "Publicação da fonte diverge do seu selo.".into(),
    };
    wire.add_variants("factorSources", &vec![divergent]);

    // The case uses the current library version.
    for assignment in &mut preparation.assignments {
        for factor in &mut assignment.factors {
            factor.source_ref.source_id = version.source_id.clone();
            factor.source_ref.version = version.version;
            factor.source_ref.hash = version.hash.clone();
        }
    }
    let mut prepared = case.document.clone();
    prepared.factor_preparation = Some(preparation);
    let case = ops::update_appraisal(
        &state,
        &appraisal_id,
        case.revision,
        prepared,
        "Fatores preparados.",
    )
    .await
    .expect("caso preparado");

    let args = json!({ "appraisalId": appraisal_id, "expectedRevision": case.revision });
    let homogenization = ops::run_factor_homogenization(&state, &appraisal_id, case.revision)
        .await
        .expect("homogeneização");
    wire.command("run_factor_homogenization", args, "execution");
    wire.add_variants("execution", &homogenization);
    wire.add_variants(
        "executions",
        &vec![SealedListItem::Verified { record: Box::new(homogenization) }],
    );

    let args = json!({
        "appraisalId": appraisal_id,
        "expectedRevision": case.revision,
        "selection": {
            "contract": sanitation_preview::contract(),
            "criterion": sanitation_preview::criterion_ref()
        }
    });
    let sanitation = ops::run_factor_sanitation_preview(
        &state,
        &appraisal_id,
        case.revision,
        arg(&args, "selection"),
    )
    .await
    .expect("prévia de saneamento");
    wire.command("run_factor_sanitation_preview", args, "execution");
    wire.add_variants("execution", &sanitation);

    let args = json!({
        "appraisalId": appraisal_id,
        "expectedRevision": case.revision,
        "selection": {
            "contract": mean_interval::contract(),
            "familyRef": mean_interval::family_ref()
        }
    });
    let interval = ops::run_factor_mean_interval(
        &state,
        &appraisal_id,
        case.revision,
        arg(&args, "selection"),
    )
    .await
    .expect("intervalo da média");
    wire.command("run_factor_mean_interval", args, "execution");
    wire.add_variants("execution", &interval);
    let execution_id = interval.id.to_string();
    let subject_id = case.document.subjects[0].id;

    let args = json!({ "executionId": execution_id });
    let framing =
        ops::factor_documentary_framing(&state, &execution_id).await.expect("enquadramento");
    wire.command("factor_documentary_framing", args.clone(), "factorDocumentaryFraming");
    wire.record("factorDocumentaryFraming", &framing);
    let conversion = ops::factor_value_conversion(&state, &execution_id).await.expect("conversão");
    wire.command("factor_value_conversion", args, "factorValueConversion");
    wire.record("factorValueConversion", &conversion);

    let args = json!({
        "executionId": execution_id, "subjectId": subject_id, "idempotencyKey": "memoria-1"
    });
    let memory = ops::generate_factor_document(
        &state,
        &execution_id,
        &subject_id.to_string(),
        "memoria-1".into(),
    )
    .await
    .expect("memória de fatores");
    wire.command("generate_factor_document", args, "factorDocument");
    wire.record_probed("factorDocument", &memory);
    let memories = ops::list_factor_documents(&state, &appraisal_id).await.expect("memórias");
    wire.command(
        "list_factor_documents",
        json!({ "appraisalId": appraisal_id }),
        "factorDocuments",
    );
    wire.record_probed("factorDocuments", &memories);
    let divergent = SealedListItem::<FactorDocument>::IntegrityIncident {
        id: memory.id,
        reason: "Montagem da memória de fatores diverge do selo registrado.".into(),
    };
    wire.add_variants("factorDocuments", &vec![divergent]);
    let document_id = memory.id.to_string();
    let readiness =
        ops::factor_document_readiness(&state, &document_id).await.expect("prontidão da memória");
    wire.command(
        "factor_document_readiness",
        json!({ "documentId": document_id }),
        "factorDocumentReadiness",
    );
    wire.record("factorDocumentReadiness", &readiness);
    let destination = dir.join("memoria-de-fatores.docx");
    let exported = ops::export_factor_document_docx_to_path(&state, &document_id, &destination)
        .await
        .expect("exportar memória");
    wire.command(
        "export_factor_document_docx",
        json!({ "documentId": document_id, "destinationPath": destination }),
        "exportReportResult",
    );
    wire.add_variants("exportReportResult", &exported);

    let args = json!({ "appraisalId": appraisal_id, "intent": {
        "executionId": execution_id, "subjectId": subject_id, "objective": "market_value",
        "kind": "central", "intervalRequested": true
    }});
    let domain =
        ops::factor_adoption_domain(&state, &appraisal_id, arg::<AdoptionIntent>(&args, "intent"))
            .await
            .expect("domínio de adoção");
    wire.command("factor_adoption_domain", args, "factorAdoptionDomain");
    wire.record("factorAdoptionDomain", &domain);

    // `decision` records the regression's, with the whole framing review sealed inside. The list
    // adds only the item around the record, so it is recorded over this case, which needs none.
    let basis = ops::adoption_basis(&state, &appraisal_id, &execution_id, &subject_id.to_string())
        .await
        .expect("base de adoção");
    let input = DecisionInput {
        execution_id: interval.id,
        subject_id,
        value: basis.point_estimate,
        justification: "Adoção central da média homogeneizada pelo intervalo qualificado.".into(),
        professional_name: String::new(),
        professional_registration: String::new(),
        framing_review_id: None,
        arbitration_insufficiency: None,
    };
    let decision =
        ops::record_decision(&state, &appraisal_id, input).await.expect("adoção por fatores");
    let decisions = ops::list_decisions(&state, &appraisal_id).await.expect("decisões");
    let [SealedListItem::Verified { record }] = decisions.as_slice() else {
        panic!("a lista precisa trazer só a decisão conferida")
    };
    assert_eq!(record.id, decision.id);
    wire.command("list_decisions", json!({ "appraisalId": appraisal_id }), "decisions");
    wire.record_probed("decisions", &decisions);
    let divergent = SealedListItem::<Decision>::IntegrityIncident {
        id: decision.id,
        reason: "Integridade de decisão profissional divergente do selo registrado.".into(),
    };
    wire.add_variants("decisions", &vec![divergent]);

    // F4: exclude the outlier the preview recognized, in one act.
    let professional =
        ops::factor_professional_declaration(&state).await.expect("declaração profissional");
    wire.command("factor_professional_declaration", json!({}), "factorProfessionalDeclaration");
    wire.record("factorProfessionalDeclaration", &professional);
    let preview = state
        .service()
        .frozen_calculation(sanitation.id)
        .expect("cálculo congelado")
        .recognized
        .into_wire();
    let round = &preview["preview"]["rounds"][0];
    let source_evidence = &case.document.evidence[0];
    let command = json!({
        "contract": sample_judgments::contract(),
        "idempotencyKey": "00000000-0000-4000-8000-00000000f4f4",
        "subjectId": subject_id,
        "expectedHead": { "revision": case.revision, "documentHash": case.document_hash },
        "professional": {
            "credentialId": professional.credential_id,
            "credentialHash": professional.credential_hash
        },
        "kind": "apply_prefix",
        "cursor": {
            "preview": {
                "executionId": sanitation.id, "inputHash": sanitation.input_hash,
                "snapshotHash": sanitation.snapshot_hash, "resultHash": sanitation.result_hash,
                "sanitationPreviewContract": preview["sanitation_preview_contract"],
                "criterionRef": preview["criterion_ref"],
                "initialStateHash": preview["preview"]["initialStateHash"]
            },
            "continuedFrom": null,
            "confirmedPrefixCount": 0
        },
        "decisions": [{
            "roundIndex": round["index"], "elementId": round["candidate"]["elementId"],
            "inputStateHash": round["inputStateHash"], "outputStateHash": round["outputStateHash"],
            "basis": { "kind": "observation_review", "evidenceRefs": [{
                "evidenceId": source_evidence.id, "sha256": source_evidence.artifact.sha256
            }]},
            "justification": REASON
        }]
    });
    let args = json!({ "appraisalId": appraisal_id, "command": command });
    let outcome = ops::confirm_factor_sample_judgments(&state, &appraisal_id, command)
        .await
        .expect("julgamento da amostra");
    wire.command("confirm_factor_sample_judgments", args, "factorSampleOutcome");
    wire.record("factorSampleOutcome", &outcome);
    let acts = ops::list_factor_sample_acts(&state, &appraisal_id).await.expect("atos");
    wire.command(
        "list_factor_sample_acts",
        json!({ "appraisalId": appraisal_id }),
        "factorSampleActs",
    );
    wire.record_probed("factorSampleActs", &acts);
}
