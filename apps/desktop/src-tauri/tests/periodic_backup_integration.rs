//! Periodic backup (#29): the backup the opening takes when the last one is overdue, the warning
//! of a failed one, and the preference file of this machine. Every folder here is temporary.

use aimob_desktop::{
    commands::ops,
    error::ErrorCode,
    on_window_page_load,
    periodic_backup::{
        BackupInterval, MAX_KEEP, PREFERENCES_FILENAME, PeriodicBackupPreferences,
        PeriodicBackupStatus, load_preferences, run_at_opening,
    },
    state::DesktopState,
};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use tauri::webview::PageLoadEvent;
use tempfile::tempdir;

fn open(dir: &Path) -> DesktopState {
    DesktopState::open_in_dir(dir).expect("estado local")
}

async fn status(state: &DesktopState) -> PeriodicBackupStatus {
    ops::get_periodic_backup(state).await.expect("situação do backup periódico")
}

/// Opens the application over `dir` and waits for its periodic backup to settle.
async fn opening(dir: &Path) -> (DesktopState, PeriodicBackupStatus) {
    let state = open(dir);
    run_at_opening(&state).await;
    let status = status(&state).await;
    assert!(status.settled);
    (state, status)
}

fn periodic_files(folder: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(folder) else { return Vec::new() };
    let mut files: Vec<PathBuf> = entries
        .map(|entry| entry.expect("entrada").path())
        .filter(|path| path.file_name().unwrap().to_str().unwrap().starts_with("aimob-periodic-"))
        .collect();
    files.sort();
    files
}

/// The name of `backup` with another date, as an older backup of the same installation has.
fn dated(backup: &Path, stamp: &str) -> PathBuf {
    let stem = backup.file_stem().unwrap().to_str().unwrap();
    backup.with_file_name(format!("{}{stamp}.zip", &stem[..stem.len() - stamp.len()]))
}

async fn save(state: &DesktopState, preferences: PeriodicBackupPreferences) {
    ops::save_periodic_backup_preferences(state, preferences).await.expect("gravar preferência");
}

#[tokio::test]
async fn overdue_opening_takes_a_backup_the_verified_restore_accepts() {
    let dir = tempdir().expect("tempdir");
    let (state, first) = opening(dir.path()).await;
    let taken = periodic_files(&state.backups_dir());
    assert_eq!(taken.len(), 1, "ligado por padrão, na pasta de dados do aplicativo");
    assert!(first.last_backup_at.is_some());
    assert_eq!(first.warning, None);

    // Within the interval, another opening takes none.
    let (_, second) = opening(dir.path()).await;
    assert_eq!(periodic_files(&state.backups_dir()), taken);
    assert_eq!(second.last_backup_at, first.last_backup_at);

    // Once the last one is older than the interval, the next opening takes another.
    let old = dated(&taken[0], "20200101-000000");
    fs::rename(&taken[0], &old).expect("envelhecer o backup");
    assert_eq!(status(&state).await.last_backup_at.as_deref(), Some("2020-01-01T00:00:00+00:00"));
    opening(dir.path()).await;
    let both = periodic_files(&state.backups_dir());
    assert_eq!(both.len(), 2);
    assert_eq!(both[0], old);

    let clean = tempdir().expect("outra máquina");
    let restored = ops::restore_backup_from_path(&open(clean.path()), &both[1])
        .await
        .expect("a restauração verificada aceita o pacote");
    assert!(restored.restored);
}

#[tokio::test]
async fn rotation_keeps_n_periodic_backups_and_spares_the_others() {
    let dir = tempdir().expect("tempdir");
    let (state, _) = opening(dir.path()).await;
    let folder = state.backups_dir();
    let taken = periodic_files(&folder).remove(0);
    for stamp in ["20200101-000000", "20200102-000000", "20200103-000000"] {
        fs::copy(&taken, dated(&taken, stamp)).expect("backup antigo");
    }
    fs::remove_file(&taken).expect("sem backup recente");
    let spared = [
        "aimob-backup-20200101-000000.zip",
        "aimob-pre-update-0.2.0-20200101-000000.zip",
        "aimob-pre-restore-20200101-000000-0a1b2c3d.zip",
    ]
    .map(|name| folder.join(name));
    for path in &spared {
        fs::write(path, b"do usuario").expect("outro backup");
    }
    save(&state, PeriodicBackupPreferences { keep: 2, ..Default::default() }).await;

    opening(dir.path()).await;

    let kept = periodic_files(&folder);
    assert_eq!(kept.len(), 2, "{kept:?}");
    assert_eq!(kept[0], dated(&taken, "20200103-000000"));
    assert!(spared.iter().all(|path| path.exists()));
}

#[tokio::test]
async fn failed_backup_warns_removes_nothing_and_leaves_the_application_usable() {
    let dir = tempdir().expect("tempdir");
    let (state, _) = opening(dir.path()).await;
    let taken = periodic_files(&state.backups_dir()).remove(0);
    let olds = ["20200101-000000", "20200102-000000"].map(|stamp| dated(&taken, stamp));
    for old in &olds {
        fs::copy(&taken, old).expect("backup antigo");
    }
    fs::remove_file(&taken).expect("sem backup recente");
    save(&state, PeriodicBackupPreferences { keep: 1, ..Default::default() }).await;
    drop(state);
    // The evidence of a case is gone from the disk: the export refuses to write the package.
    let state = open(dir.path());
    let appraisal = plant_case_with_lost_evidence(&state).await;

    run_at_opening(&state).await;

    let after = status(&state).await;
    assert!(after.settled);
    let warning = after.warning.expect("aviso da falha");
    assert!(warning.contains(&*state.backups_dir().to_string_lossy()), "{warning}");
    assert_eq!(periodic_files(&state.backups_dir()), olds);
    ops::get_appraisal(&state, &appraisal).await.expect("o aplicativo segue utilizável");
}

async fn plant_case_with_lost_evidence(state: &DesktopState) -> String {
    let document = crate::desktop_ipc_integration::sample_document(uuid::Uuid::new_v4());
    let subject = document.subjects[0].id.to_string();
    let created = ops::create_appraisal(state, document).await.expect("avaliação");
    ops::upload_evidence(
        state,
        aimob_desktop::commands::UploadEvidenceRequest {
            appraisal_id: created.id.to_string(),
            expected_revision: created.revision,
            subject_ids: vec![subject],
            origin: "Vistoria".into(),
            original_name: "fachada.png".into(),
            media_type: "image/png".into(),
            bytes: Some(b"\x89PNG\r\n\x1a\nfoto".to_vec()),
            file_path: None,
        },
    )
    .await
    .expect("evidência");
    let blobs = state.blobs_dir().join("sha256");
    for entry in fs::read_dir(blobs).expect("blobs") {
        fs::remove_file(entry.expect("entrada").path()).expect("perder a evidência");
    }
    created.id.to_string()
}

#[tokio::test]
async fn folder_that_cannot_be_written_warns_and_does_not_stop_the_opening() {
    let dir = tempdir().expect("tempdir");
    let elsewhere = tempdir().expect("destino");
    let folder = elsewhere.path().join("backups");
    let state = open(dir.path());
    save(&state, PeriodicBackupPreferences { folder: Some(folder.clone()), ..Default::default() })
        .await;
    // Where the folder was there is now a file: nothing can be created in it.
    fs::remove_dir(&folder).expect("pasta criada ao gravar");
    fs::write(&folder, b"arquivo").expect("arquivo no lugar da pasta");

    let (state, after) = opening(dir.path()).await;
    let warning = after.warning.expect("aviso da falha");
    assert!(warning.contains(&*folder.to_string_lossy()), "{warning}");
    ops::list_appraisals(&state).await.expect("o aplicativo segue utilizável");
}

#[tokio::test]
async fn turned_off_takes_none_and_warns_only_after_long() {
    let dir = tempdir().expect("tempdir");
    let off = PeriodicBackupPreferences { enabled: false, ..Default::default() };
    save(&open(dir.path()), off.clone()).await;

    let (state, recent) = opening(dir.path()).await;
    assert!(periodic_files(&state.backups_dir()).is_empty());
    assert_eq!((recent.last_backup_at, recent.warning), (None, None));

    let path = dir.path().join(PREFERENCES_FILENAME);
    let mut stored: Value =
        serde_json::from_slice(&fs::read(&path).expect("arquivo")).expect("json");
    let since = stored["disabledSince"].as_u64().expect("data do desligamento");
    stored["disabledSince"] = json!(since - 31 * 24 * 60 * 60);
    fs::write(&path, stored.to_string()).expect("desligado há 31 dias");
    assert!(status(&state).await.warning.expect("aviso").contains("desligado há mais de 30 dias"));

    // Saving again while it is off keeps the date; turning it on clears the warning.
    save(&state, PeriodicBackupPreferences { keep: 3, ..off }).await;
    assert!(status(&state).await.warning.is_some());
    save(&state, PeriodicBackupPreferences::default()).await;
    assert_eq!(status(&state).await.warning, None);
}

#[tokio::test]
async fn preference_survives_reopening_and_stays_out_of_the_database() {
    let dir = tempdir().expect("tempdir");
    let elsewhere = tempdir().expect("destino");
    let chosen = PeriodicBackupPreferences {
        enabled: true,
        interval: BackupInterval::Weekly,
        folder: Some(elsewhere.path().join("AIMOB")),
        keep: 3,
    };
    save(&open(dir.path()), chosen.clone()).await;

    let (state, after) = opening(dir.path()).await;
    assert_eq!(after.preferences, chosen);
    let in_chosen = periodic_files(&elsewhere.path().join("AIMOB"));
    assert_eq!(in_chosen.len(), 1);
    assert!(periodic_files(&state.backups_dir()).is_empty());

    // Restoring that package elsewhere does not carry the preference along.
    let other = tempdir().expect("outra máquina");
    let target = open(other.path());
    ops::restore_backup_from_path(&target, &in_chosen[0]).await.expect("restaurar");
    assert_eq!(status(&target).await.preferences, PeriodicBackupPreferences::default());
}

#[tokio::test]
async fn invalid_preference_is_refused_and_an_invalid_file_falls_back_to_the_default() {
    let dir = tempdir().expect("tempdir");
    let state = open(dir.path());
    let defaults = PeriodicBackupPreferences::default();
    assert_eq!(load_preferences(dir.path()), defaults, "sem arquivo");
    for refused in [
        PeriodicBackupPreferences { keep: 0, ..defaults.clone() },
        PeriodicBackupPreferences { keep: MAX_KEEP + 1, ..defaults.clone() },
        PeriodicBackupPreferences { folder: Some("relativa".into()), ..defaults.clone() },
        PeriodicBackupPreferences { folder: Some("".into()), ..defaults.clone() },
    ] {
        let error = ops::save_periodic_backup_preferences(&state, refused.clone())
            .await
            .expect_err("preferência inválida");
        assert_eq!(error.code, ErrorCode::Invalid, "{refused:?}");
    }
    let path = dir.path().join(PREFERENCES_FILENAME);
    assert!(!path.exists());

    save(&state, defaults.clone()).await;
    let valid: Value = serde_json::from_slice(&fs::read(&path).expect("arquivo")).expect("json");
    for keep in [json!(0), json!(-1), json!(MAX_KEEP + 1), json!("todos"), Value::Null] {
        let mut stored = valid.clone();
        stored["preferences"]["keep"] = keep.clone();
        fs::write(&path, stored.to_string()).expect("adulterar");
        assert_eq!(load_preferences(dir.path()), defaults, "{keep}");
    }
    fs::write(&path, b"{corrompido").expect("corromper");
    assert_eq!(load_preferences(dir.path()), defaults);
}

/// The loaded page asks for the backup without waiting for it, once per opening.
#[tokio::test]
async fn loaded_page_starts_the_backup_in_the_background_and_a_reload_does_not_repeat_it() {
    let dir = tempdir().expect("tempdir");
    let state = open(dir.path());
    on_window_page_load(&state, PageLoadEvent::Started);
    assert!(!status(&state).await.settled);

    on_window_page_load(&state, PageLoadEvent::Finished);
    let deadline = Instant::now() + Duration::from_secs(30);
    while !status(&state).await.settled {
        assert!(Instant::now() < deadline, "o backup da abertura não terminou");
        std::thread::sleep(Duration::from_millis(20));
    }
    for file in periodic_files(&state.backups_dir()) {
        fs::remove_file(file).expect("sem backup: vencido de novo");
    }

    run_at_opening(&state).await;
    assert!(periodic_files(&state.backups_dir()).is_empty());
}
