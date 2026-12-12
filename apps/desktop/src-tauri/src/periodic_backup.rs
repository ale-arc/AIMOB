//! Periodic local backup (#29): the preference of this machine, the backup taken at the opening
//! when the last one is overdue, and the status the bench shows.
//!
//! The preference lives in a file beside the database, like the one of the updater: restoring a
//! backup or moving it to another machine never changes it. Which files are periodic backups, and
//! which of them the rotation removes, is the core's rule (`aimob_core::periodic_backup`).

use crate::{
    error::{DesktopError, DesktopResult},
    state::DesktopState,
};
use aimob_core::periodic_backup::PeriodicBackups;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    num::NonZeroUsize,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard, PoisonError},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

/// File under the application data directory that keeps the periodic backup preference.
pub const PREFERENCES_FILENAME: &str = "periodic-backup-preferences.json";
/// Most backups the rotation may be asked to keep.
pub const MAX_KEEP: usize = 100;
const DEFAULT_KEEP: usize = 7;

const DAY: Duration = Duration::from_secs(24 * 60 * 60);
/// How long the periodic backup may stay off before the bench warns about it.
const LONG_DISABLED: Duration = Duration::from_secs(30 * 24 * 60 * 60);

/// How old the last periodic backup may get before the opening takes another.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum BackupInterval {
    Daily,
    Weekly,
}

impl BackupInterval {
    fn duration(self) -> Duration {
        match self {
            Self::Daily => DAY,
            Self::Weekly => 7 * DAY,
        }
    }
}

/// Periodic backup preference of this machine. On by default, in the application's own
/// `backups\` folder.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PeriodicBackupPreferences {
    pub enabled: bool,
    pub interval: BackupInterval,
    /// `None` is the default folder, wherever the application data directory is.
    pub folder: Option<PathBuf>,
    /// How many periodic backups stay in the folder.
    pub keep: usize,
}

impl Default for PeriodicBackupPreferences {
    fn default() -> Self {
        Self { enabled: true, interval: BackupInterval::Daily, folder: None, keep: DEFAULT_KEEP }
    }
}

impl PeriodicBackupPreferences {
    /// How many backups to keep; a number out of range is refused, never read as "keep none".
    fn keep(&self) -> DesktopResult<NonZeroUsize> {
        NonZeroUsize::new(self.keep).filter(|keep| keep.get() <= MAX_KEEP).ok_or_else(|| {
            DesktopError::invalid(format!(
                "A quantidade de backups periódicos a manter deve ficar entre 1 e {MAX_KEEP}."
            ))
        })
    }

    fn validate(&self) -> DesktopResult<()> {
        self.keep()?;
        if let Some(folder) = &self.folder
            && !folder.is_absolute()
        {
            return Err(DesktopError::invalid(
                "A pasta do backup periódico precisa ser um caminho completo.",
            ));
        }
        Ok(())
    }
}

/// What the preference file holds: the preference and since when it is off.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct StoredPreferences {
    preferences: PeriodicBackupPreferences,
    /// Unix time, in seconds, of the change that turned the periodic backup off.
    disabled_since: Option<u64>,
}

/// What the bench shows about the periodic backup.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PeriodicBackupStatus {
    pub preferences: PeriodicBackupPreferences,
    pub default_folder: PathBuf,
    /// Instant of the last periodic backup found in the folder.
    pub last_backup_at: Option<String>,
    /// Whether this opening already finished looking at the periodic backup; until then a new
    /// backup or a failure may still show up.
    pub settled: bool,
    /// Why the local data may be without a recent periodic backup, in words for the person.
    pub warning: Option<String>,
}

/// What became of the periodic backup of this opening.
#[derive(Clone, Debug, Default)]
enum Opening {
    /// The page has not loaded yet.
    #[default]
    Waiting,
    Running,
    Settled(Option<String>),
}

/// The periodic backup of this opening, shared by the opening and the status command.
#[derive(Default)]
pub struct OpeningBackup(Mutex<Opening>);

impl OpeningBackup {
    fn lock(&self) -> MutexGuard<'_, Opening> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// True for the first call of this opening; a page reload does not repeat the backup.
    fn begin(&self) -> bool {
        let mut opening = self.lock();
        let first = matches!(*opening, Opening::Waiting);
        if first {
            *opening = Opening::Running;
        }
        first
    }

    fn settle(&self, failure: Option<String>) {
        *self.lock() = Opening::Settled(failure);
    }
}

fn now_unix() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |elapsed| elapsed.as_secs())
}

fn preferences_path(data_dir: &Path) -> PathBuf {
    data_dir.join(PREFERENCES_FILENAME)
}

/// Reads the file; a missing, unreadable or invalid one yields the default and never blocks
/// opening.
fn load_stored(data_dir: &Path) -> StoredPreferences {
    let Ok(raw) = fs::read(preferences_path(data_dir)) else {
        return StoredPreferences::default();
    };
    serde_json::from_slice::<StoredPreferences>(&raw)
        .ok()
        .filter(|stored| stored.preferences.validate().is_ok())
        .unwrap_or_else(|| {
            tracing::warn!("preferência de backup periódico ilegível; usando o padrão");
            StoredPreferences::default()
        })
}

/// Periodic backup preference of this machine.
pub fn load_preferences(data_dir: &Path) -> PeriodicBackupPreferences {
    load_stored(data_dir).preferences
}

/// Validates and writes the preference through a temporary file renamed over the previous one.
/// Turning the backup off dates it; saving again while it is off keeps that date.
pub fn save_preferences(
    data_dir: &Path,
    preferences: PeriodicBackupPreferences,
) -> DesktopResult<()> {
    preferences.validate()?;
    if preferences.enabled
        && let Some(folder) = &preferences.folder
    {
        fs::create_dir_all(folder).map_err(|error| {
            DesktopError::io(format!(
                "Não foi possível usar a pasta {} para o backup periódico: {error}",
                folder.display()
            ))
        })?;
    }
    let disabled_since = (!preferences.enabled)
        .then(|| load_stored(data_dir).disabled_since.unwrap_or_else(now_unix));
    let stored = StoredPreferences { preferences, disabled_since };
    let rendered = serde_json::to_vec_pretty(&stored).map_err(|_| {
        DesktopError::internal("Falha ao preparar a preferência de backup periódico.")
    })?;
    let path = preferences_path(data_dir);
    let temporary = path.with_extension("json.tmp");
    fs::write(&temporary, rendered)?;
    fs::rename(&temporary, &path)?;
    Ok(())
}

/// The periodic backups of this installation in the folder the preference points to.
fn backups_of(state: &DesktopState, preferences: &PeriodicBackupPreferences) -> PeriodicBackups {
    let folder = preferences.folder.clone().unwrap_or_else(|| state.backups_dir());
    let machine = std::env::var("COMPUTERNAME").unwrap_or_default();
    PeriodicBackups::new(folder, &format!("{machine}\n{}", state.data_dir().display()))
}

/// Takes the periodic backup when it is on and the last one is overdue, with the same export as
/// the manual backup.
async fn take_if_overdue(state: &DesktopState) -> DesktopResult<()> {
    let preferences = load_preferences(state.data_dir());
    if !preferences.enabled {
        return Ok(());
    }
    let keep = preferences.keep()?;
    let backups = backups_of(state, &preferences);
    state
        .run_blocking(move |service| {
            if backups.is_overdue(preferences.interval.duration())? {
                service.take_periodic_backup(&backups, keep)?;
            }
            Ok::<_, DesktopError>(())
        })
        .await
}

/// Runs the opening's periodic backup once and remembers how it ended. A failure goes to the log
/// by category and to the bench as a warning; the application goes on.
pub async fn run_at_opening(state: &DesktopState) {
    if !state.opening_backup().begin() {
        return;
    }
    let failure = match take_if_overdue(state).await {
        Ok(()) => None,
        Err(error) => {
            tracing::warn!(error_code = error.code.as_str(), "backup periódico não concluído");
            let preferences = load_preferences(state.data_dir());
            Some(format!(
                "O backup periódico não foi gravado em {}: {} O AIMOB tenta de novo na próxima \
                 abertura.",
                backups_of(state, &preferences).folder().display(),
                with_final_period(&error.message),
            ))
        }
    };
    state.opening_backup().settle(failure);
}

fn with_final_period(message: &str) -> String {
    format!("{}.", message.trim_end().trim_end_matches('.'))
}

/// Preference, last backup and the warning of this machine, in this order of urgency: the failure
/// of this opening, a folder that cannot be read, and a backup off for long.
pub fn status(state: &DesktopState) -> PeriodicBackupStatus {
    let StoredPreferences { preferences, disabled_since } = load_stored(state.data_dir());
    let opening = state.opening_backup().lock().clone();
    let (settled, failure) = match opening {
        Opening::Waiting | Opening::Running => (false, None),
        Opening::Settled(failure) => (true, failure),
    };
    let backups = backups_of(state, &preferences);
    let (last_backup_at, unreadable) = match backups.last_taken_at() {
        Ok(last) => (last, None),
        Err(error) => (
            None,
            Some(format!(
                "Não foi possível ler a pasta de backups {}: {}",
                backups.folder().display(),
                with_final_period(&error.to_string()),
            )),
        ),
    };
    let warning = if preferences.enabled {
        failure.or(unreadable)
    } else {
        let off_for = now_unix().saturating_sub(disabled_since.unwrap_or_default());
        (off_for > LONG_DISABLED.as_secs()).then(|| {
            "O backup periódico está desligado há mais de 30 dias. Ligue-o em Backup periódico \
             ou exporte um backup."
                .to_owned()
        })
    };
    PeriodicBackupStatus {
        preferences,
        default_folder: state.backups_dir(),
        last_backup_at,
        settled,
        warning,
    }
}
