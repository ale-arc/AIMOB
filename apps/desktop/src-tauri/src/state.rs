use crate::{
    error::{DesktopError, DesktopResult},
    files::require_non_blank_path,
    periodic_backup::OpeningBackup,
    searches::RunningSearches,
};
use aimob_core::{
    AppraisalService, LocalFsBlobStore, SqliteStore,
    report_pdf::{ConverterDetector, SystemConverters},
};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

pub const DATABASE_FILENAME: &str = "aimob.db";
pub const BLOBS_DIRNAME: &str = "blobs";
pub const PREVIEW_DIRNAME: &str = "preview-cache";
pub const BACKUPS_DIRNAME: &str = "backups";
pub const LOGS_DIRNAME: &str = "logs";

/// Diagnostic log directory under an application data directory; known before the state opens so
/// the log can record a failed opening.
pub fn logs_dir_in(data_dir: &Path) -> PathBuf {
    data_dir.join(LOGS_DIRNAME)
}

/// Concrete local application service backed by SQLite and content-addressed disk storage.
pub type DesktopService = AppraisalService<SqliteStore, LocalFsBlobStore>;

/// Shared Tauri managed state holding the initialized application service and local directories.
#[derive(Clone)]
pub struct DesktopState {
    service: Arc<DesktopService>,
    data_dir: PathBuf,
    converters: Arc<dyn ConverterDetector>,
    searches: Arc<RunningSearches>,
    /// Whether this opening already asked for its orphan sweep.
    opening_swept: Arc<AtomicBool>,
    opening_backup: Arc<OpeningBackup>,
}

impl DesktopState {
    /// Opens or initializes `aimob.db` (WAL) and `blobs/` under `data_dir`; PDF converters are
    /// looked for on the machine when a PDF command asks.
    pub fn open_in_dir(data_dir: impl AsRef<Path>) -> DesktopResult<Self> {
        let data_dir = data_dir.as_ref().to_path_buf();
        require_non_blank_path(&data_dir, "Diretório de dados do aplicativo inválido.")?;
        fs::create_dir_all(&data_dir)?;
        let store = SqliteStore::open(data_dir.join(DATABASE_FILENAME))?;
        let blobs = LocalFsBlobStore::new(data_dir.join(BLOBS_DIRNAME))?;
        // Before any write: temporaries a crash left mid-write go; a failure must not keep the
        // application from opening, and the next start tries again.
        if let Err(err) = blobs.collect_abandoned_temporaries() {
            tracing::warn!(error = %err, "falha ao remover temporários abandonados");
        }
        Ok(Self {
            service: Arc::new(AppraisalService::new(store, blobs)),
            data_dir,
            converters: Arc::new(SystemConverters),
            searches: Arc::default(),
            opening_swept: Arc::default(),
            opening_backup: Arc::default(),
        })
    }

    /// Removes, on a thread of its own, the files a deletion could not (a crash after the
    /// commit, or a sweep the closing cut short); the opening does not wait for it (#72). Only
    /// the first call per opening asks; later ones (a page reload) return at once (#110). A
    /// failure goes to the log, and the next deletion or start tries again.
    pub fn sweep_orphans_after_opening(&self) {
        if !self.opening_swept.swap(true, Ordering::SeqCst) {
            self.service.request_orphan_sweep();
        }
    }

    /// Replaces how PDF converters are found (a double in tests).
    pub fn with_converter_detector(mut self, detector: Arc<dyn ConverterDetector>) -> Self {
        self.converters = detector;
        self
    }

    /// Returns the PDF converter detector.
    pub fn converter_detector(&self) -> Arc<dyn ConverterDetector> {
        Arc::clone(&self.converters)
    }

    /// Model searches running now, one per appraisal, with their cancellation signals.
    pub fn searches(&self) -> &Arc<RunningSearches> {
        &self.searches
    }

    /// The periodic backup of this opening and how it ended.
    pub fn opening_backup(&self) -> &OpeningBackup {
        &self.opening_backup
    }

    /// Returns a cloned handle to the underlying `aimob-core` service.
    pub fn service(&self) -> Arc<DesktopService> {
        Arc::clone(&self.service)
    }

    /// Returns the root application data directory.
    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    /// Returns the expected SQLite database path.
    pub fn db_path(&self) -> PathBuf {
        self.data_dir.join(DATABASE_FILENAME)
    }

    /// Returns the root directory of the content-addressed blob store.
    pub fn blobs_dir(&self) -> PathBuf {
        self.data_dir.join(BLOBS_DIRNAME)
    }

    /// Returns the directory used to materialize verified preview files for system opening.
    pub fn preview_dir(&self) -> PathBuf {
        self.data_dir.join(PREVIEW_DIRNAME)
    }

    /// Returns the directory of the automatic backups: before a restore, before an update and, by
    /// default, the periodic ones.
    pub fn backups_dir(&self) -> PathBuf {
        self.data_dir.join(BACKUPS_DIRNAME)
    }

    /// Returns the directory of the daily rotating diagnostic log.
    pub fn logs_dir(&self) -> PathBuf {
        logs_dir_in(&self.data_dir)
    }

    /// Executes a synchronous `aimob-core` or filesystem operation off the main UI/async thread,
    /// inside the caller's span so core events (such as SQLite lock timing) keep the IPC command.
    pub async fn run_blocking<T, E, F>(&self, op: F) -> DesktopResult<T>
    where
        T: Send + 'static,
        E: Into<DesktopError> + Send + 'static,
        F: FnOnce(Arc<DesktopService>) -> std::result::Result<T, E> + Send + 'static,
    {
        let service = self.service();
        let span = tracing::Span::current();
        tauri::async_runtime::spawn_blocking(move || span.in_scope(|| op(service)))
            .await
            .map_err(|_| {
                DesktopError::internal("Falha ao concluir a operação local em segundo plano.")
            })?
            .map_err(Into::into)
    }
}
