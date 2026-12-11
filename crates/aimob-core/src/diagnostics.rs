//! Diagnostic package: local logs plus versions and record counts, without any appraisal data.
//!
//! The package never carries `aimob.db`, blobs or record content: only the log files the shell
//! hands over, the versions of the app, engine and database schema, the operating system, and the
//! number of records per table. It reuses the atomic ZIP writer of the backup.

use crate::{
    Result, SqliteStore,
    backup::{BackupCounts, database_census, write_zip_atomically},
    service::ENGINE_VERSION,
    sqlite::SCHEMA_VERSION,
};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Current diagnostic package format version.
pub const DIAGNOSTIC_FORMAT_VERSION: u32 = 1;

const MANIFEST_ENTRY_NAME: &str = "diagnostico.json";
const LOGS_ENTRY_PREFIX: &str = "logs/";

/// One local log file handed over by the shell, identified by its bare file name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogFile {
    pub name: String,
    pub bytes: Vec<u8>,
}

/// What the shell contributes to the package: its own version and the log files it owns.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiagnosticInput {
    pub app_version: String,
    pub logs: Vec<LogFile>,
}

/// `diagnostico.json`: versions, environment and counts; never record content.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DiagnosticManifest {
    pub format_version: u32,
    pub app_version: String,
    pub engine_version: String,
    /// Schema version read from the local database; absent when the database could not be read.
    pub schema_version: Option<i64>,
    /// Newest schema version this build knows how to migrate to.
    pub supported_schema_version: i64,
    pub os: String,
    pub arch: String,
    pub created_at: String,
    /// Records per table; absent when the database could not be read.
    pub counts: Option<BackupCounts>,
    /// Error category when the database could not be read (the message is left out on purpose).
    pub database_error: Option<String>,
    pub log_files: Vec<String>,
}

/// Summary returned after writing a diagnostic package.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticExportSummary {
    pub path: PathBuf,
    pub sha256: String,
    pub size_bytes: usize,
    pub manifest: DiagnosticManifest,
}

/// Default suggested `.zip` filename for diagnostic exports.
pub fn default_diagnostic_filename() -> String {
    let stamp = crate::calendar::now_file_stamp();
    format!("aimob-diagnostico-{stamp}.zip")
}

/// Writes the diagnostic ZIP. A database that cannot be read does not stop the export: the
/// package still goes out with the logs and the error category, since that is when it matters.
pub fn export_diagnostic(
    store: &SqliteStore,
    input: DiagnosticInput,
    destination: &Path,
) -> Result<DiagnosticExportSummary> {
    let (schema_version, counts, database_error) = match database_census(store) {
        Ok((version, counts)) => (version, Some(counts), None),
        Err(error) => (None, None, Some(error.category().to_string())),
    };
    let entries: Vec<(String, Vec<u8>)> = input
        .logs
        .into_iter()
        .map(|log| (format!("{LOGS_ENTRY_PREFIX}{}", log.name), log.bytes))
        .collect();
    let manifest = DiagnosticManifest {
        format_version: DIAGNOSTIC_FORMAT_VERSION,
        app_version: input.app_version,
        engine_version: ENGINE_VERSION.to_string(),
        schema_version,
        supported_schema_version: SCHEMA_VERSION,
        os: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        created_at: crate::calendar::now_rfc3339(),
        counts,
        database_error,
        log_files: entries.iter().map(|(name, _)| name.clone()).collect(),
    };
    let manifest_bytes = serde_json::to_vec_pretty(&manifest)?;

    let mut zip_inputs: Vec<(&str, &[u8])> = Vec::with_capacity(1 + entries.len());
    zip_inputs.push((MANIFEST_ENTRY_NAME, &manifest_bytes));
    for (name, bytes) in &entries {
        zip_inputs.push((name.as_str(), bytes.as_slice()));
    }
    let (path, sha256, size_bytes) = write_zip_atomically(destination, &zip_inputs)?;
    Ok(DiagnosticExportSummary { path, sha256, size_bytes, manifest })
}
