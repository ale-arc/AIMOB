use super::{SqliteStore, migrations::apply_migrations};
use crate::{CoreError, Result};
use rusqlite::{Connection, params};
use std::{
    ffi::OsString,
    fs, io,
    ops::{Deref, DerefMut},
    panic::Location,
    path::{Path, PathBuf},
    sync::MutexGuard,
    time::{Duration, Instant},
};
use uuid::Uuid;

/// Wait for, or hold of, the connection lock at or above which the diagnostic log hears about it.
pub const LOCK_TIMING_THRESHOLD: Duration = Duration::from_millis(50);
/// `tracing` target of the lock timing events.
pub const LOCK_TIMING_TARGET: &str = "aimob_core::sqlite::lock";

/// Guard providing deref access to the locked SQLite connection. Dropping it logs the hold time
/// when it reaches [`LOCK_TIMING_THRESHOLD`].
pub struct SqliteConnectionGuard<'a> {
    guard: MutexGuard<'a, Option<Connection>>,
    acquired_at: Instant,
    waited: Duration,
    caller: &'static Location<'static>,
}

impl Drop for SqliteConnectionGuard<'_> {
    fn drop(&mut self) {
        let held = self.acquired_at.elapsed();
        if held >= LOCK_TIMING_THRESHOLD {
            tracing::info!(
                target: LOCK_TIMING_TARGET,
                held_ms = millis(held),
                wait_ms = millis(self.waited),
                caller = %self.caller,
                "conexão SQLite retida acima do limiar"
            );
        }
    }
}

fn millis(duration: Duration) -> u64 {
    u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
}

impl Deref for SqliteConnectionGuard<'_> {
    type Target = Connection;

    fn deref(&self) -> &Self::Target {
        self.guard.as_ref().expect("validated active SQLite connection")
    }
}

impl DerefMut for SqliteConnectionGuard<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.guard.as_mut().expect("validated active SQLite connection")
    }
}

pub(super) fn configure_file_connection(path: &Path) -> Result<Connection> {
    let mut conn = Connection::open(path)?;
    conn.execute_batch(
        "PRAGMA foreign_keys = ON;
         PRAGMA busy_timeout = 5000;",
    )?;
    // Migrations run before `journal_mode = WAL`, so a database refused as newer is left untouched.
    apply_migrations(&mut conn)?;
    conn.execute_batch(
        "PRAGMA journal_mode = WAL;
         PRAGMA synchronous = NORMAL;",
    )?;
    Ok(conn)
}

fn sqlite_sidecar_path(db_path: &Path, suffix: &str) -> PathBuf {
    let mut os = OsString::from(db_path.as_os_str());
    os.push(suffix);
    PathBuf::from(os)
}

fn remove_file_if_exists(path: &Path) -> Result<()> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(err.into()),
    }
}

fn remove_sqlite_sidecars(db_path: &Path) -> Result<()> {
    remove_file_if_exists(&sqlite_sidecar_path(db_path, "-wal"))?;
    remove_file_if_exists(&sqlite_sidecar_path(db_path, "-shm"))?;
    Ok(())
}

impl SqliteStore {
    /// Acquires the underlying SQLite connection lock for store-level extensions and tests.
    ///
    /// A wait at or above [`LOCK_TIMING_THRESHOLD`] is logged with the caller's location, which
    /// names the store operation without each call site having to pass a name.
    #[track_caller]
    pub fn connection(&self) -> Result<SqliteConnectionGuard<'_>> {
        let caller = Location::caller();
        let requested_at = Instant::now();
        let guard = self
            .conn
            .lock()
            .map_err(|_| CoreError::persistence("Falha ao acessar a conexão SQLite local."))?;
        let acquired_at = Instant::now();
        let waited = acquired_at.duration_since(requested_at);
        if waited >= LOCK_TIMING_THRESHOLD {
            tracing::warn!(
                target: LOCK_TIMING_TARGET,
                wait_ms = millis(waited),
                caller = %caller,
                "espera pela conexão SQLite acima do limiar"
            );
        }
        if guard.is_none() {
            return Err(CoreError::persistence("Conexão SQLite local indisponível."));
        }
        Ok(SqliteConnectionGuard { guard, acquired_at, waited, caller })
    }

    /// Writes a consistent single-file SQLite snapshot via `VACUUM INTO` even while WAL is active.
    #[track_caller]
    pub fn vacuum_into(&self, destination: &Path) -> Result<()> {
        if destination.as_os_str().is_empty() || destination.to_string_lossy().trim().is_empty() {
            return Err(CoreError::invalid("Caminho de snapshot SQLite inválido."));
        }
        if destination.exists() {
            return Err(CoreError::invalid("O arquivo de destino do snapshot já existe."));
        }
        let dest_str = destination
            .to_str()
            .ok_or_else(|| CoreError::invalid("Caminho de snapshot SQLite não é UTF-8 válido."))?;
        let conn = self.connection()?;
        conn.execute("VACUUM INTO ?1", params![dest_str])?;
        Ok(())
    }

    /// Atomically replaces the file-backed SQLite database from a validated snapshot file.
    pub fn replace_database_from_file(&self, staged_db_path: &Path) -> Result<()> {
        if !staged_db_path.is_file() {
            return Err(CoreError::invalid(
                "Arquivo de banco preparado para restauração inválido.",
            ));
        }
        let mut guard = self
            .conn
            .lock()
            .map_err(|_| CoreError::persistence("Falha ao acessar a conexão SQLite local."))?;
        let db_path = self.path.as_deref().ok_or_else(|| {
            CoreError::invalid("Banco SQLite em memória não suporta substituição em arquivo.")
        })?;

        // Drop active connection first so Windows releases all handles on aimob.db/-wal/-shm.
        drop(guard.take());

        let prev_backup =
            sqlite_sidecar_path(db_path, &format!(".restore-prev-{}", Uuid::new_v4()));

        let replace_result: Result<Connection> = (|| {
            remove_sqlite_sidecars(db_path)?;
            if db_path.exists() {
                fs::rename(db_path, &prev_backup)?;
            }
            let mut src = fs::File::open(staged_db_path)?;
            let mut dst = fs::File::create(db_path)?;
            io::copy(&mut src, &mut dst)?;
            dst.sync_all()?;
            drop(dst);
            configure_file_connection(db_path)
        })();

        match replace_result {
            Ok(new_conn) => {
                *guard = Some(new_conn);
                let _ = remove_file_if_exists(&prev_backup);
                Ok(())
            }
            Err(err) => {
                let _ = remove_sqlite_sidecars(db_path);
                let _ = remove_file_if_exists(db_path);
                if prev_backup.exists() {
                    let _ = fs::rename(&prev_backup, db_path);
                }
                if db_path.exists()
                    && let Ok(restored_conn) = configure_file_connection(db_path)
                {
                    *guard = Some(restored_conn);
                }
                Err(err)
            }
        }
    }
}
