//! Application updates (#745): the channel compiled into this build, the local preference that
//! turns the startup check off, the wire shapes of a check and of an install, and the update the
//! user saw and may confirm.
//!
//! The channel (public key of the updater and manifest URL) is read from the environment of the
//! release build, not from the repository: a build without both values never looks for updates.
//! The private key that signs the manifest artifacts lives only on the machine that publishes.

use crate::error::{DesktopError, DesktopResult};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
};
use tauri::Url;
use tauri_plugin_updater::Update;
use tokio::sync::Mutex;

/// File under the application data directory that keeps the update preference of this machine.
pub const PREFERENCES_FILENAME: &str = "update-preferences.json";

/// Public key of the updater (`tauri signer generate`), set by `bun run release:windows`.
const BUILD_PUBKEY: Option<&str> = option_env!("AIMOB_UPDATER_PUBKEY");
/// URL of the signed `latest.json` manifest, set by `bun run release:windows`.
const BUILD_ENDPOINT: Option<&str> = option_env!("AIMOB_UPDATER_ENDPOINT");

/// Where this build looks for updates and the key that must have signed them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpdateChannel {
    pub pubkey: String,
    pub endpoint: Url,
}

impl UpdateChannel {
    /// The channel compiled into this binary; `None` when the build carried no updater key.
    pub fn from_build() -> Option<Self> {
        Self::from_parts(BUILD_PUBKEY, BUILD_ENDPOINT)
    }

    /// Both values present, non-blank and the endpoint a valid URL; otherwise no channel.
    pub fn from_parts(pubkey: Option<&str>, endpoint: Option<&str>) -> Option<Self> {
        let pubkey = pubkey.map(str::trim).filter(|key| !key.is_empty())?;
        let endpoint = Url::parse(endpoint?.trim()).ok()?;
        Some(Self { pubkey: pubkey.to_owned(), endpoint })
    }
}

/// Update preference of this machine. Defaults to checking at every opening.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UpdatePreferences {
    pub check_on_startup: bool,
}

impl Default for UpdatePreferences {
    fn default() -> Self {
        Self { check_on_startup: true }
    }
}

fn preferences_path(data_dir: &Path) -> PathBuf {
    data_dir.join(PREFERENCES_FILENAME)
}

/// Reads the preference; a missing or unreadable file yields the default and never blocks opening.
pub fn load_preferences(data_dir: &Path) -> UpdatePreferences {
    let path = preferences_path(data_dir);
    let Ok(raw) = fs::read(&path) else {
        return UpdatePreferences::default();
    };
    serde_json::from_slice(&raw).unwrap_or_else(|_| {
        tracing::warn!("preferência de atualização ilegível; usando o padrão");
        UpdatePreferences::default()
    })
}

/// Writes the preference through a temporary file renamed over the previous one.
pub fn save_preferences(data_dir: &Path, preferences: UpdatePreferences) -> DesktopResult<()> {
    fs::create_dir_all(data_dir)?;
    let path = preferences_path(data_dir);
    let temporary = path.with_extension("json.tmp");
    let rendered = serde_json::to_vec_pretty(&preferences).map_err(|_| {
        DesktopError::internal("Falha ao preparar a preferência de atualização para gravação.")
    })?;
    fs::write(&temporary, rendered)?;
    fs::rename(&temporary, &path)?;
    Ok(())
}

/// Outcome of one look at the update channel.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum UpdateStatus {
    /// This build carries no update channel.
    Disabled,
    UpToDate,
    Available,
    /// The channel could not be read (offline, server down, malformed manifest).
    Unavailable,
}

/// A newer version announced by the manifest, shown to the user before any installation.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AvailableUpdate {
    pub version: String,
    pub notes: Option<String>,
    pub published_at: Option<String>,
}

impl AvailableUpdate {
    pub fn from_update(update: &Update) -> Self {
        let published_at =
            update.raw_json.get("pub_date").and_then(|date| date.as_str()).map(str::to_owned);
        Self {
            version: update.version.clone(),
            notes: update.body.clone().filter(|notes| !notes.trim().is_empty()),
            published_at,
        }
    }
}

/// Result of `check_for_update`.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UpdateCheck {
    pub status: UpdateStatus,
    pub current_version: String,
    pub available: Option<AvailableUpdate>,
}

impl UpdateCheck {
    pub fn without_update(status: UpdateStatus) -> Self {
        Self {
            status,
            current_version: aimob_core::version::APP_VERSION.to_owned(),
            available: None,
        }
    }
}

/// Result of `install_update`: the backup taken and the installer started.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct InstallUpdateResult {
    pub version: String,
    pub backup_path: String,
}

/// The update the last check announced; only this one may be installed.
#[derive(Default)]
pub struct PendingUpdate(Mutex<Option<Update>>);

impl PendingUpdate {
    pub async fn replace(&self, update: Option<Update>) {
        *self.0.lock().await = update;
    }

    /// The announced update, when it is the version the user confirmed. It stays announced, so a
    /// failed download can be tried again.
    pub async fn confirmed(&self, version: &str) -> DesktopResult<Update> {
        match self.0.lock().await.as_ref() {
            Some(update) if update.version == version.trim() => Ok(update.clone()),
            _ => Err(DesktopError::conflict(
                "A atualização confirmada não é a última anunciada. Procure atualizações novamente.",
            )),
        }
    }
}

/// Name of the automatic backup saved under `backups\` before an update is installed.
pub fn backup_filename(target_version: &str) -> String {
    let stamp = aimob_core::calendar::now_file_stamp();
    // The version comes from the manifest: keep only what SemVer allows in a file name.
    let version: String = target_version
        .trim()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || matches!(c, '.' | '-') { c } else { '-' })
        .collect();
    format!("aimob-pre-update-{version}-{stamp}.zip")
}

/// Log category of an updater failure; the message itself (URLs, server text) stays out of the log.
pub fn failure_category(error: &tauri_plugin_updater::Error) -> &'static str {
    use tauri_plugin_updater::Error;
    match error {
        Error::Reqwest(_) | Error::Network(_) => "network",
        Error::Minisign(_)
        | Error::SignatureUtf8(_)
        | Error::Base64(_)
        | Error::SignedVersionMismatch { .. }
        | Error::MissingSignedVersion => "signature",
        Error::ReleaseNotFound
        | Error::TargetNotFound(_)
        | Error::TargetsNotFound(_)
        | Error::Serialization(_)
        | Error::Semver(_) => "manifest",
        _ => "other",
    }
}
