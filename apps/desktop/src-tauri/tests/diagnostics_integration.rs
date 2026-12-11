//! Diagnostic log and package (#743): commands invoked through the real Tauri IPC layer (mock
//! runtime) are traced into the rolling file, and no appraisal content reaches the log or the ZIP.
//!
//! The global subscriber is process-wide, so every test in this binary logs to the same shared
//! directory; each test asserts only on markers of its own.

use aimob_core::{sqlite::SCHEMA_VERSION, version::APP_VERSION};
use aimob_desktop::{
    commands::{self, ops},
    diagnostics::{self, collect_log_files},
    state::{DesktopState, logs_dir_in},
};
use serde_json::{Value, json};
use std::{fs, path::Path, sync::OnceLock};
use tauri::{
    WebviewWindow, WebviewWindowBuilder,
    ipc::{CallbackFn, InvokeBody},
    test::{INVOKE_KEY, MockRuntime, mock_builder, mock_context, noop_assets},
    webview::InvokeRequest,
};
use tempfile::{TempDir, tempdir};
use uuid::Uuid;

/// Data directory whose `logs/` receives the process-wide subscriber.
fn shared_data_dir() -> &'static Path {
    static SHARED: OnceLock<TempDir> = OnceLock::new();
    SHARED
        .get_or_init(|| {
            let dir = tempdir().expect("tempdir");
            diagnostics::install_panic_hook();
            diagnostics::init(&logs_dir_in(dir.path()));
            dir
        })
        .path()
}

fn log_text() -> String {
    collect_log_files(&logs_dir_in(shared_data_dir()))
        .into_iter()
        .map(|log| String::from_utf8_lossy(&log.bytes).into_owned())
        .collect::<Vec<_>>()
        .join("\n")
}

fn mock_webview(state: DesktopState) -> WebviewWindow<MockRuntime> {
    let app = mock_builder()
        .manage(state)
        .invoke_handler(tauri::generate_handler![
            commands::profile::save_local_profile,
            commands::appraisals::list_appraisals,
            commands::appraisals::get_appraisal,
            commands::appraisals::create_appraisal,
            commands::appraisals::update_appraisal,
        ])
        .build(mock_context(noop_assets()))
        .expect("mock app");
    WebviewWindowBuilder::new(&app, "main", Default::default()).build().expect("mock webview")
}

fn invoke(webview: &WebviewWindow<MockRuntime>, cmd: &str, args: Value) -> Result<Value, Value> {
    tauri::test::get_ipc_response(
        webview,
        InvokeRequest {
            cmd: cmd.into(),
            callback: CallbackFn(0),
            error: CallbackFn(1),
            url: "http://tauri.localhost".parse().expect("url"),
            body: InvokeBody::Json(args),
            headers: Default::default(),
            invoke_key: INVOKE_KEY.to_string(),
        },
    )
    .map(|body| body.deserialize::<Value>().expect("json response"))
}

/// Minimal appraisal whose every free-text and numeric field carries `marker`.
fn marked_document(marker: &str, subject_id: Uuid) -> Value {
    let sample: Vec<_> = (0..6)
        .map(|i| {
            json!({
                "id": format!("E-{i}"),
                "values": { "area": 60.0 + f64::from(i) * 5.0, "unit_price": 987_654.321 + f64::from(i) },
                "excluded": false,
                "justification": "",
                "source": format!("Imobiliária {marker}"),
                "address": format!("Rua {marker}, {i}"),
                "collectedAt": "2026-11-15",
                "dataNature": "offer"
            })
        })
        .collect();
    json!({
        "title": format!("Avaliação {marker}"),
        "purpose": format!("Finalidade {marker}"),
        "objective": format!("Objetivo {marker}"),
        "baseDate": "2026-11-21",
        "dependent": { "key": "unit_price", "label": "Valor unitário", "unit": "R$/m²", "representation": "quantitative" },
        "variables": [{ "key": "area", "label": "Área", "unit": "m²", "representation": "quantitative" }],
        "subjects": [{
            "id": subject_id,
            "designation": format!("Imóvel {marker}"),
            "values": { "area": 87.5 },
            "dossier": {
                "characterization": {
                    "address": format!("Endereço {marker}"),
                    "registration": format!("Matrícula {marker}"),
                    "documentaryDescription": format!("Descrição {marker}"),
                    "physicalDescription": format!("Estado {marker}"),
                    "occupation": format!("Ocupação {marker}")
                },
                "assumptions": format!("Premissa {marker}"),
                "limitations": format!("Limitação {marker}")
            }
        }],
        "sample": sample,
        "independentVariables": ["area"],
        "requester": { "name": format!("Cliente {marker}"), "identification": marker, "contact": marker }
    })
}

#[test]
fn failing_ipc_command_logs_its_name_appraisal_and_error_category() {
    shared_data_dir();
    let dir = tempdir().expect("tempdir");
    let webview = mock_webview(DesktopState::open_in_dir(dir.path()).expect("state"));
    let missing = Uuid::new_v4().to_string();

    let error = invoke(&webview, "get_appraisal", json!({ "appraisalId": missing }))
        .expect_err("unknown appraisal must fail");
    assert_eq!(error["code"], "not_found");

    let log = log_text();
    let lines: Vec<&str> = log.lines().filter(|line| line.contains(&missing)).collect();
    assert!(
        lines.iter().any(|line| line.contains("get_appraisal") && line.contains("início")),
        "start line missing: {lines:#?}"
    );
    assert!(
        lines.iter().any(|line| line.contains("get_appraisal")
            && line.contains("not_found")
            && line.contains("outcome=\"error\"")
            && line.contains("duration_ms=")),
        "failure line missing: {lines:#?}"
    );
}

#[test]
fn successful_ipc_command_logs_ok_outcome() {
    shared_data_dir();
    let dir = tempdir().expect("tempdir");
    let webview = mock_webview(DesktopState::open_in_dir(dir.path()).expect("state"));
    let created = invoke(
        &webview,
        "create_appraisal",
        json!({ "document": marked_document("ok-outcome", Uuid::new_v4()) }),
    )
    .expect("create");
    let id = created["id"].as_str().expect("id").to_string();
    invoke(&webview, "get_appraisal", json!({ "appraisalId": id })).expect("get");

    let log = log_text();
    assert!(
        log.lines().any(|line| line.contains("get_appraisal")
            && line.contains(&id)
            && line.contains("outcome=\"ok\"")),
        "ok line missing for {id}"
    );
}

#[test]
fn marked_appraisal_data_never_reaches_the_log_or_the_diagnostic_package() {
    const MARKER: &str = "MARCADOR-PRIVADO-7c1e";
    let data_dir = shared_data_dir();
    let state = DesktopState::open_in_dir(data_dir).expect("state");
    let webview = mock_webview(state.clone());

    invoke(
        &webview,
        "save_local_profile",
        json!({ "input": {
            "evaluatorName": format!("Avaliador {MARKER}"),
            "professionalRegistration": MARKER,
            "officeName": format!("Escritório {MARKER}"),
            "city": format!("Cidade {MARKER}")
        }}),
    )
    .expect("profile");
    let created = invoke(
        &webview,
        "create_appraisal",
        json!({ "document": marked_document(MARKER, Uuid::new_v4()) }),
    )
    .expect("create");
    let id = created["id"].as_str().expect("id").to_string();
    let document = created["document"].clone();
    invoke(
        &webview,
        "update_appraisal",
        json!({ "appraisalId": id, "expectedRevision": 1, "document": document,
                "justification": format!("Ajuste {MARKER}") }),
    )
    .expect("update");
    // Stale revision: the error message may echo input, but only its category is logged.
    let stale = invoke(
        &webview,
        "update_appraisal",
        json!({ "appraisalId": id, "expectedRevision": 1, "document": document,
                "justification": format!("Conflito {MARKER}") }),
    )
    .expect_err("stale revision");
    assert_eq!(stale["code"], "conflict");
    invoke(&webview, "list_appraisals", json!({})).expect("list");
    // A command argument that is not a UUID is not echoed as the appraisal identifier.
    invoke(&webview, "get_appraisal", json!({ "appraisalId": MARKER })).expect_err("invalid id");

    let log = log_text();
    assert!(log.contains(&id), "the appraisal UUID is logged");
    assert!(!log.contains(MARKER), "marker leaked into the log");
    assert!(!log.contains("987654"), "sample value leaked into the log");

    let package_dir = tempdir().expect("tempdir");
    let destination = package_dir.path().join("diagnostico.zip");
    let result =
        tauri::async_runtime::block_on(ops::export_diagnostic_to_path(&state, &destination))
            .expect("export diagnostic");
    let manifest = result.manifest.expect("manifest");
    assert_eq!(manifest.app_version, APP_VERSION);
    assert!(manifest.engine_version.starts_with("aimob-engine:"));
    assert_eq!(manifest.schema_version, Some(SCHEMA_VERSION));
    assert_eq!(manifest.os, std::env::consts::OS);
    assert!(manifest.counts.expect("counts").appraisals >= 1);
    assert!(manifest.log_files.iter().all(|name| name.starts_with("logs/aimob.")));
    assert!(!manifest.log_files.is_empty());

    // Entries are stored uncompressed, so the raw bytes expose any content that slipped in.
    let zip = fs::read(&destination).expect("read zip");
    let raw = String::from_utf8_lossy(&zip);
    assert!(!raw.contains(MARKER), "marker leaked into the diagnostic package");
    assert!(!raw.contains("987654"), "sample value leaked into the diagnostic package");
    assert!(!raw.contains("SQLite format 3"), "database leaked into the diagnostic package");
    assert!(!raw.contains("aimob.db") && !raw.contains("blobs/"), "no database or blob entry");
    assert!(raw.contains("diagnostico.json") && raw.contains(&id), "manifest and logs packaged");
}

#[test]
fn panic_hook_records_message_location_and_backtrace() {
    shared_data_dir();
    let outcome = std::panic::catch_unwind(|| panic!("panic-de-teste-3f9a"));
    assert!(outcome.is_err());

    let log = log_text();
    let line = log
        .lines()
        .find(|line| line.contains("panic-de-teste-3f9a"))
        .expect("panic line in the log");
    assert!(line.contains("diagnostics_integration.rs"), "location missing: {line}");
    assert!(line.contains("backtrace="), "backtrace missing: {line}");
}

#[test]
fn unusable_log_directory_never_stops_the_app() {
    let dir = tempdir().expect("tempdir");
    let not_a_dir = dir.path().join("arquivo");
    fs::write(&not_a_dir, b"x").expect("file");

    assert!(diagnostics::file_subscriber(&not_a_dir.join("logs")).is_err());
    diagnostics::init(&not_a_dir.join("logs"));
}

#[test]
fn log_collection_ignores_foreign_files_and_missing_directories() {
    let dir = tempdir().expect("tempdir");
    assert!(collect_log_files(&dir.path().join("ausente")).is_empty());
    fs::write(dir.path().join("aimob.2026-12-01.log"), b"a").expect("log");
    fs::write(dir.path().join("aimob.db"), b"db").expect("db");
    fs::write(dir.path().join("outro.2026-12-01.log"), b"b").expect("other");
    let names: Vec<_> = collect_log_files(dir.path()).into_iter().map(|log| log.name).collect();
    assert_eq!(names, ["aimob.2026-12-01.log"]);
}
