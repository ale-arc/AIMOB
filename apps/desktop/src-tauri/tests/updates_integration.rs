//! Updates (#745): the check against a `latest.json` served on localhost, the signature check of
//! the downloaded package (valid and tampered), the offline case, the backup taken before an
//! installation and the local preference.
//!
//! `tests/fixtures/updater` holds a public key made only for these tests, a package and its
//! signature (`tauri signer sign`). The private key was discarded; it signs nothing else.

use aimob_core::version::APP_VERSION;
use aimob_desktop::{
    commands::ops,
    error::ErrorCode,
    state::DesktopState,
    updates::{
        PREFERENCES_FILENAME, PendingUpdate, UpdateChannel, UpdatePreferences, UpdateStatus,
        backup_filename, load_preferences,
    },
};
use serde_json::json;
use std::{
    fs,
    io::{BufRead, BufReader, Write},
    net::{TcpListener, TcpStream},
    path::{Path, PathBuf},
    thread,
};
use tauri::{
    App, Url,
    test::{MockRuntime, mock_builder, mock_context, noop_assets},
};
use tempfile::tempdir;

const PACKAGE: &str = "/package.bin";
const TAMPERED: &str = "/tampered.bin";

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/updater").join(name)
}

fn read_fixture(name: &str) -> String {
    fs::read_to_string(fixture(name)).expect("fixture do updater")
}

/// Mock application with the updater plugin and the same empty `plugins.updater` section that
/// `tauri.conf.json` carries.
fn mock_app() -> App<MockRuntime> {
    let mut context = mock_context(noop_assets());
    context.config_mut().plugins.0.insert("updater".into(), json!({ "pubkey": "" }));
    mock_builder()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .build(context)
        .expect("mock app")
}

/// Serves the manifest and the packages on `127.0.0.1` until the test process ends.
fn serve(manifest_version: &str, package_path: &str) -> Url {
    let listener = TcpListener::bind("127.0.0.1:0").expect("porta local");
    let base = format!("http://{}", listener.local_addr().expect("endereço local"));
    let target = tauri_plugin_updater::target().expect("alvo do updater");
    let manifest = json!({
        "version": manifest_version,
        "notes": "Correções do laudo.",
        "pub_date": "2026-12-01T12:00:00Z",
        "platforms": {
            target: {
                "signature": read_fixture("payload.bin.sig"),
                "url": format!("{base}{package_path}"),
            }
        }
    })
    .to_string();
    let package = fs::read(fixture("payload.bin")).expect("pacote de teste");
    let mut tampered = package.clone();
    tampered[0] ^= 0xff;
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            respond(stream, &manifest, &package, &tampered);
        }
    });
    Url::parse(&format!("{base}/latest.json")).expect("url do manifesto")
}

fn respond(mut stream: TcpStream, manifest: &str, package: &[u8], tampered: &[u8]) {
    let mut request_line = String::new();
    let mut reader = BufReader::new(stream.try_clone().expect("clone do socket"));
    reader.read_line(&mut request_line).expect("linha da requisição");
    loop {
        let mut header = String::new();
        if reader.read_line(&mut header).expect("cabeçalho") <= 2 {
            break;
        }
    }
    let path = request_line.split_whitespace().nth(1).unwrap_or("/");
    let (status, body): (&str, &[u8]) = match path {
        "/latest.json" => ("200 OK", manifest.as_bytes()),
        PACKAGE => ("200 OK", package),
        TAMPERED => ("200 OK", tampered),
        _ => ("404 Not Found", b""),
    };
    let head =
        format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(body);
}

fn channel(endpoint: Url) -> UpdateChannel {
    UpdateChannel { pubkey: read_fixture("test-key.pub"), endpoint }
}

#[tokio::test]
async fn build_without_channel_never_looks_for_updates() {
    let app = mock_app();
    let pending = PendingUpdate::default();
    let check = ops::check_for_update(app.handle(), None, &pending).await;
    assert_eq!(check.status, UpdateStatus::Disabled);
    assert_eq!(check.current_version, APP_VERSION);
    assert!(check.available.is_none());
    assert_eq!(UpdateChannel::from_parts(Some(" "), Some("https://example.com/latest.json")), None);
    assert_eq!(UpdateChannel::from_parts(Some("chave"), Some("não é url")), None);
    assert_eq!(UpdateChannel::from_parts(Some("chave"), None), None);
}

#[tokio::test]
async fn newer_version_is_announced_and_its_signed_package_verifies() {
    let app = mock_app();
    let pending = PendingUpdate::default();
    let check =
        ops::check_for_update(app.handle(), Some(&channel(serve("99.0.0", PACKAGE))), &pending)
            .await;

    assert_eq!(check.status, UpdateStatus::Available);
    let available = check.available.expect("atualização anunciada");
    assert_eq!(available.version, "99.0.0");
    assert_eq!(available.notes.as_deref(), Some("Correções do laudo."));
    assert_eq!(available.published_at.as_deref(), Some("2026-12-01T12:00:00Z"));

    let update = pending.confirmed("99.0.0").await.expect("versão confirmada");
    let bytes = ops::download_verified(&update).await.expect("assinatura válida");
    assert_eq!(bytes, fs::read(fixture("payload.bin")).expect("pacote"));
}

#[tokio::test]
async fn tampered_package_is_refused() {
    let app = mock_app();
    let pending = PendingUpdate::default();
    ops::check_for_update(app.handle(), Some(&channel(serve("99.0.0", TAMPERED))), &pending).await;

    let update = pending.confirmed("99.0.0").await.expect("versão confirmada");
    let error = ops::download_verified(&update).await.expect_err("assinatura inválida");
    assert_eq!(error.code, ErrorCode::Integrity);
    // Same check `Update::install` runs before starting the installer.
    assert!(update.verify(&fs::read(fixture("payload.bin")).expect("pacote")).is_ok());
}

#[tokio::test]
async fn only_the_announced_version_can_be_confirmed() {
    let app = mock_app();
    let pending = PendingUpdate::default();
    let refused = |result: Result<_, aimob_desktop::error::DesktopError>| match result {
        Ok(_) => panic!("versão não anunciada foi aceita"),
        Err(error) => error.code,
    };
    assert_eq!(refused(pending.confirmed("99.0.0").await), ErrorCode::Conflict);

    ops::check_for_update(app.handle(), Some(&channel(serve("99.0.0", PACKAGE))), &pending).await;
    assert_eq!(refused(pending.confirmed("98.0.0").await), ErrorCode::Conflict);
}

#[tokio::test]
async fn same_or_older_version_is_up_to_date() {
    let app = mock_app();
    let pending = PendingUpdate::default();
    let check =
        ops::check_for_update(app.handle(), Some(&channel(serve("0.0.1", PACKAGE))), &pending)
            .await;
    assert_eq!(check.status, UpdateStatus::UpToDate);
    assert!(check.available.is_none());
}

#[tokio::test]
async fn offline_check_is_unavailable_and_does_not_fail() {
    let closed = {
        let listener = TcpListener::bind("127.0.0.1:0").expect("porta local");
        listener.local_addr().expect("endereço local")
    };
    let endpoint = Url::parse(&format!("http://{closed}/latest.json")).expect("url");
    let app = mock_app();
    let pending = PendingUpdate::default();
    let check = ops::check_for_update(app.handle(), Some(&channel(endpoint)), &pending).await;
    assert_eq!(check.status, UpdateStatus::Unavailable);
    assert!(pending.confirmed("99.0.0").await.is_err());
}

#[tokio::test]
async fn backup_is_saved_under_backups_before_an_update() {
    let dir = tempdir().expect("tempdir");
    let state = DesktopState::open_in_dir(dir.path()).expect("estado local");
    let backup = ops::backup_before_update(&state, "99.0.0").await.expect("backup");

    assert!(backup.exported);
    let path = PathBuf::from(backup.path.expect("caminho do backup"));
    assert_eq!(path.parent(), Some(state.backups_dir().as_path()));
    let name = path.file_name().and_then(|name| name.to_str()).expect("nome");
    assert!(name.starts_with("aimob-pre-update-99.0.0-") && name.ends_with(".zip"), "{name}");
    aimob_core::backup::inspect_backup(&path).expect("backup íntegro");
    assert!(backup_filename("1.2.3").starts_with("aimob-pre-update-1.2.3-"));
}

#[tokio::test]
async fn startup_check_preference_defaults_on_and_persists() {
    let dir = tempdir().expect("tempdir");
    let state = DesktopState::open_in_dir(dir.path()).expect("estado local");
    assert!(ops::get_update_preferences(&state).check_on_startup);

    let off = UpdatePreferences { check_on_startup: false };
    assert_eq!(ops::save_update_preferences(&state, off).expect("gravar"), off);
    assert_eq!(ops::get_update_preferences(&state), off);

    fs::write(dir.path().join(PREFERENCES_FILENAME), b"{corrompido").expect("corromper");
    assert_eq!(load_preferences(dir.path()), UpdatePreferences::default());
}
