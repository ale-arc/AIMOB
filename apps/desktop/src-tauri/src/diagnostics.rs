//! Local diagnostic log: daily rotating file under `<app_data>/logs`, panic hook, IPC tracing.
//!
//! Privacy rule: the log carries command names, appraisal UUIDs, durations and error categories
//! only. Request payloads, documents, error messages (which may echo input) and profile data never
//! reach it. A logging failure is reported on stderr and never stops the application.

use crate::error::DesktopResult;
use aimob_core::{diagnostics::LogFile, version::APP_VERSION};
use std::{backtrace::Backtrace, fs, future::Future, path::Path, time::Instant};
use tracing::{Instrument, Level, Subscriber};
use tracing_appender::rolling::{InitError, RollingFileAppender, Rotation};
use uuid::Uuid;

/// Log files kept on disk; older daily files are deleted when a new one starts.
pub const MAX_LOG_FILES: usize = 14;
/// Default verbosity of the local log.
pub const DEFAULT_LOG_LEVEL: Level = Level::INFO;
const LOG_FILE_PREFIX: &str = "aimob";
const LOG_FILE_SUFFIX: &str = "log";

/// Builds the subscriber that writes plain-text events to the daily rolling file in `log_dir`.
pub fn file_subscriber(
    log_dir: &Path,
) -> Result<impl Subscriber + Send + Sync + 'static, InitError> {
    let appender = RollingFileAppender::builder()
        .rotation(Rotation::DAILY)
        .filename_prefix(LOG_FILE_PREFIX)
        .filename_suffix(LOG_FILE_SUFFIX)
        .max_log_files(MAX_LOG_FILES)
        .build(log_dir)?;
    Ok(tracing_subscriber::fmt()
        .with_writer(appender)
        .with_ansi(false)
        .with_max_level(DEFAULT_LOG_LEVEL)
        .finish())
}

/// Installs the global file subscriber. Never fails: without a usable log directory the app keeps
/// running and only stderr hears about it.
pub fn init(log_dir: &Path) {
    let subscriber = match fs::create_dir_all(log_dir) {
        Ok(()) => file_subscriber(log_dir).map_err(|err| err.to_string()),
        Err(err) => Err(err.to_string()),
    };
    match subscriber {
        Ok(subscriber) => {
            if tracing::subscriber::set_global_default(subscriber).is_err() {
                eprintln!("[aimob] log de diagnóstico já estava inicializado.");
            }
            tracing::info!(
                app_version = APP_VERSION,
                os = std::env::consts::OS,
                arch = std::env::consts::ARCH,
                "aplicativo iniciado"
            );
        }
        Err(err) => eprintln!("[aimob] log de diagnóstico desativado: {err}"),
    }
}

/// Records panic message, location and backtrace before the default hook runs.
pub fn install_panic_hook() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let location = info
            .location()
            .map(|at| format!("{}:{}:{}", at.file(), at.line(), at.column()))
            .unwrap_or_else(|| "desconhecido".to_string());
        let message = info.payload_as_str().unwrap_or("panic sem mensagem textual");
        let backtrace = Backtrace::force_capture();
        tracing::error!(%location, %backtrace, "panic: {message}");
        previous(info);
    }));
}

/// Runs one IPC command inside a span named by the command (and the appraisal UUID, when the
/// argument parses as one), recording start, duration and outcome with the error category.
pub async fn traced<T>(
    command: &'static str,
    appraisal_id: Option<&str>,
    operation: impl Future<Output = DesktopResult<T>>,
) -> DesktopResult<T> {
    let appraisal = appraisal_id
        .and_then(|raw| Uuid::parse_str(raw.trim()).ok())
        .map_or_else(|| "-".to_string(), |id| id.to_string());
    let span = tracing::info_span!("ipc", command, appraisal_id = %appraisal);
    async move {
        tracing::info!("início");
        let started = Instant::now();
        let result = operation.await;
        let duration_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
        match &result {
            Ok(_) => tracing::info!(duration_ms, outcome = "ok", "fim"),
            Err(error) => tracing::warn!(
                duration_ms,
                outcome = "error",
                error_code = error.code.as_str(),
                "fim"
            ),
        }
        result
    }
    .instrument(span)
    .await
}

/// Reads the rotated log files in `log_dir`, oldest first. Unreadable files are skipped: a
/// diagnostic export must not fail because of the log it is trying to collect.
pub fn collect_log_files(log_dir: &Path) -> Vec<LogFile> {
    let Ok(entries) = fs::read_dir(log_dir) else {
        return Vec::new();
    };
    let mut logs: Vec<LogFile> = entries
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| is_log_file_name(name))
        .filter_map(|name| {
            let bytes = fs::read(log_dir.join(&name)).ok()?;
            Some(LogFile { name, bytes })
        })
        .collect();
    logs.sort_by(|a, b| a.name.cmp(&b.name));
    logs
}

fn is_log_file_name(name: &str) -> bool {
    name.starts_with(&format!("{LOG_FILE_PREFIX}."))
        && name.ends_with(&format!(".{LOG_FILE_SUFFIX}"))
}
