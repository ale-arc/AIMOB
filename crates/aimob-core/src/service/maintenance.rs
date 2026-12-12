//! Backup, restauração e exportação de diagnóstico (somente sobre SQLite e disco local).

use super::*;

impl AppraisalService<SqliteStore, LocalFsBlobStore> {
    /// Exports an atomic ZIP backup containing a `VACUUM INTO` SQLite snapshot, referenced blobs, and SHA-256 manifest.
    /// Holds the blob gate shared while it reads, so a background sweep cannot remove a file the
    /// snapshot cites. Writing the package, which a slow drive may stretch, holds nothing.
    pub fn export_backup(&self, destination: &Path) -> Result<BackupExportSummary> {
        let contents = {
            let _shared = self.blob_gate.read().unwrap_or_else(std::sync::PoisonError::into_inner);
            backup::read_contents(&self.store, &self.blobs)?
        };
        contents.write_to(destination)
    }

    /// Writes a diagnostic ZIP with the shell's logs, versions and record counts — no database or blobs.
    pub fn export_diagnostic(
        &self,
        input: DiagnosticInput,
        destination: &Path,
    ) -> Result<DiagnosticExportSummary> {
        diagnostics::export_diagnostic(&self.store, input, destination)
    }

    /// Validates a backup package completely and restores SQLite + blobs atomically with an optional pre-restore safety backup.
    pub fn restore_backup(
        &self,
        source: &Path,
        safety_backup_dir: Option<&Path>,
    ) -> Result<BackupRestoreSummary> {
        // Exclusive: restored files land before the database that cites them, and a background
        // sweep reading the old database in between would remove them (ADR 0046, #72).
        let _exclusive = self.blob_gate.write().unwrap_or_else(std::sync::PoisonError::into_inner);
        backup::restore_backup(&self.store, &self.blobs, source, safety_backup_dir)
    }
}
