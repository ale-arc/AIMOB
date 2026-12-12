//! Periodic local backups (#29): which packages of a folder are periodic backups of this
//! installation, whether the last one is overdue, and the rotation that keeps the most recent.
//!
//! The rotation deletes files of the user, so it only ever touches a regular file, directly in
//! the folder, whose name is exactly `aimob-periodic-<origin>-<AAAAMMDD-HHMMSS>.zip`. The origin
//! tells the installations that share a folder (a network drive, a synchronized one) apart: none
//! counts or removes the backups of another.

use crate::{
    AppraisalService, BackupExportSummary, LocalFsBlobStore, Result, SqliteStore, backup, calendar,
    sha256_hex,
};
use std::{
    cmp::Reverse,
    fs, io,
    num::NonZeroUsize,
    path::{Path, PathBuf},
    time::Duration,
};
use time::OffsetDateTime;

const NAME_PREFIX: &str = "aimob-periodic-";
const NAME_SUFFIX: &str = ".zip";
const ORIGIN_LENGTH: usize = 8;

/// The periodic backups one installation keeps in one folder.
#[derive(Clone, Debug)]
pub struct PeriodicBackups {
    folder: PathBuf,
    origin: String,
}

/// A periodic backup found in the folder, with the instant its name carries.
struct Found {
    taken_at: OffsetDateTime,
    path: PathBuf,
}

impl PeriodicBackups {
    /// `installation` is any text that is stable for this installation and differs between
    /// installations; only a digest of it goes into the file names.
    pub fn new(folder: impl Into<PathBuf>, installation: &str) -> Self {
        let mut origin = sha256_hex(installation.as_bytes());
        origin.truncate(ORIGIN_LENGTH);
        Self { folder: folder.into(), origin }
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// The instant of the last periodic backup as RFC 3339 text; `None` when there is none yet.
    pub fn last_taken_at(&self) -> Result<Option<String>> {
        Ok(self.last_until(OffsetDateTime::now_utc())?.map(calendar::rfc3339))
    }

    /// Whether there is no periodic backup or the last one is older than `interval`.
    pub fn is_overdue(&self, interval: Duration) -> Result<bool> {
        self.is_overdue_at(OffsetDateTime::now_utc(), interval)
    }

    fn is_overdue_at(&self, now: OffsetDateTime, interval: Duration) -> Result<bool> {
        Ok(self.last_until(now)?.is_none_or(|last| now - last > interval))
    }

    /// A name dated after `now` comes from a clock that was wrong: were it the last backup, no
    /// other would be taken until that date.
    fn last_until(&self, now: OffsetDateTime) -> Result<Option<OffsetDateTime>> {
        Ok(self.list()?.into_iter().map(|found| found.taken_at).filter(|at| *at <= now).max())
    }

    fn path_at(&self, instant: OffsetDateTime) -> PathBuf {
        let stamp = calendar::file_stamp(instant);
        self.folder.join(format!("{NAME_PREFIX}{}-{stamp}{NAME_SUFFIX}", self.origin))
    }

    fn taken_at(&self, file_name: &str) -> Option<OffsetDateTime> {
        let stamp = file_name
            .strip_prefix(NAME_PREFIX)?
            .strip_prefix(self.origin.as_str())?
            .strip_prefix('-')?
            .strip_suffix(NAME_SUFFIX)?;
        calendar::parse_file_stamp(stamp)
    }

    /// The type comes from the directory entry itself, so a link is never followed. A folder that
    /// does not exist yet has no backups.
    fn list(&self) -> Result<Vec<Found>> {
        let entries = match fs::read_dir(&self.folder) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            entries => entries?,
        };
        let mut found = Vec::new();
        for entry in entries {
            let entry = entry?;
            let Some(taken_at) = entry.file_name().to_str().and_then(|name| self.taken_at(name))
            else {
                continue;
            };
            if entry.file_type()?.is_file() {
                found.push(Found { taken_at, path: entry.path() });
            }
        }
        Ok(found)
    }

    /// The backups beyond the `keep` most recent, `newest` (the package just written) among the
    /// kept. Another window of the application may be rotating the same folder: what it wrote
    /// after `newest` is never surplus here, or each would remove the backup of the other. A name
    /// dated after `now`, from a clock that was wrong, counts as older than any other: it would
    /// otherwise hold its place until that date.
    fn surplus(
        &self,
        newest: &Path,
        keep: NonZeroUsize,
        now: OffsetDateTime,
    ) -> Result<Vec<PathBuf>> {
        let newest_at = newest.file_name().and_then(|name| self.taken_at(name.to_str()?));
        let mut others = self.list()?;
        others.retain(|found| found.path.file_name() != newest.file_name());
        others.sort_by_key(|found| (found.taken_at > now, Reverse(found.taken_at)));
        Ok(others
            .into_iter()
            .skip(keep.get() - 1)
            .filter(|found| found.taken_at > now || Some(found.taken_at) < newest_at)
            .map(|found| found.path)
            .collect())
    }
}

/// Deletes the files and returns how many went. One that cannot be deleted (open in another
/// program) stays for the next rotation.
fn remove_files(paths: &[PathBuf]) -> usize {
    let removed = |path: &&PathBuf| match fs::remove_file(path) {
        Ok(()) => true,
        Err(error) => {
            tracing::warn!(error_kind = ?error.kind(), "backup periódico antigo não removido");
            false
        }
    };
    paths.iter().filter(removed).count()
}

/// Whether the package is known to hold no appraisal; one that cannot be read may hold some.
fn holds_no_appraisal(package: &Path) -> bool {
    backup::inspect_backup(package).is_ok_and(|manifest| manifest.counts.appraisals == 0)
}

impl AppraisalService<SqliteStore, LocalFsBlobStore> {
    /// Exports a periodic backup, verifies the written package as a restore would and only then
    /// removes the oldest ones beyond `keep`. Any failure before that removes no earlier backup.
    /// Neither does a package without appraisals remove one that may have them: the local
    /// database may have been lost, and the old package be all that is left.
    pub fn take_periodic_backup(
        &self,
        backups: &PeriodicBackups,
        keep: NonZeroUsize,
    ) -> Result<BackupExportSummary> {
        let summary = self.export_backup(&backups.path_at(OffsetDateTime::now_utc()))?;
        if let Err(error) = backup::inspect_backup(&summary.path) {
            // Left there, the refused package would count as the last backup.
            let _ = fs::remove_file(&summary.path);
            return Err(error);
        }
        match backups.surplus(&summary.path, keep, OffsetDateTime::now_utc()) {
            Ok(mut surplus) => {
                if summary.manifest.counts.appraisals == 0 {
                    surplus.retain(|path| holds_no_appraisal(path));
                }
                remove_files(&surplus);
            }
            // The new backup is safe; the next one rotates again.
            Err(_) => tracing::warn!("rotação dos backups periódicos não concluída"),
        }
        Ok(summary)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;
    use tempfile::{TempDir, tempdir};

    const DAY: Duration = Duration::from_secs(24 * 60 * 60);
    /// 2026-12-10T13:45:07Z.
    const NOW: i64 = 1_796_910_307;

    fn now() -> OffsetDateTime {
        OffsetDateTime::from_unix_timestamp(NOW).unwrap()
    }

    fn folder() -> (TempDir, PeriodicBackups) {
        let dir = tempdir().unwrap();
        let backups = PeriodicBackups::new(dir.path(), "maquina-a");
        (dir, backups)
    }

    fn plant(backups: &PeriodicBackups, instant: OffsetDateTime) -> PathBuf {
        let path = backups.path_at(instant);
        fs::write(&path, b"pacote").unwrap();
        path
    }

    fn names(dir: &Path) -> BTreeSet<String> {
        fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect()
    }

    fn rotate(backups: &PeriodicBackups, newest: &Path, keep: usize) -> usize {
        let keep = NonZeroUsize::new(keep).unwrap();
        remove_files(&backups.surplus(newest, keep, now()).unwrap())
    }

    #[test]
    fn overdue_without_a_backup_or_with_one_older_than_the_interval() {
        let (dir, backups) = folder();
        assert!(backups.is_overdue_at(now(), DAY).unwrap());
        let absent = PeriodicBackups::new(dir.path().join("ausente"), "maquina-a");
        assert!(absent.is_overdue_at(now(), DAY).unwrap());

        plant(&backups, now() - DAY);
        assert!(!backups.is_overdue_at(now(), DAY).unwrap());
        assert!(backups.is_overdue_at(now() + Duration::from_secs(1), DAY).unwrap());
    }

    #[test]
    fn a_backup_dated_in_the_future_does_not_postpone_the_next() {
        let (_dir, backups) = folder();
        plant(&backups, now() + 400 * DAY);
        assert!(backups.is_overdue_at(now(), DAY).unwrap());
        assert_eq!(backups.last_until(now()).unwrap(), None);
    }

    #[test]
    fn another_installation_neither_counts_nor_loses_its_backups() {
        let (dir, backups) = folder();
        let other = PeriodicBackups::new(dir.path(), "maquina-b");
        let theirs = plant(&other, now() - 5 * DAY);
        assert!(backups.is_overdue_at(now(), 30 * DAY).unwrap());

        let newest = plant(&backups, now());
        assert_eq!(rotate(&backups, &newest, 1), 0);
        assert!(theirs.exists());
    }

    #[test]
    fn rotation_keeps_exactly_the_most_recent() {
        let (dir, backups) = folder();
        let planted: Vec<PathBuf> =
            (0..6_u32).rev().map(|age| plant(&backups, now() - age * DAY)).collect();
        assert_eq!(rotate(&backups, &planted[5], 3), 3);
        let expected: BTreeSet<String> = planted[3..]
            .iter()
            .map(|path| path.file_name().unwrap().to_str().unwrap().to_owned())
            .collect();
        assert_eq!(names(dir.path()), expected);
    }

    #[test]
    fn rotation_never_removes_the_package_just_written() {
        let (_dir, backups) = folder();
        let future = plant(&backups, now() + 400 * DAY);
        let newest = plant(&backups, now());
        assert_eq!(rotate(&backups, &newest, 1), 1);
        assert!(newest.exists());
        assert!(!future.exists());
    }

    #[test]
    fn names_dated_in_the_future_go_before_any_other() {
        let (_dir, backups) = folder();
        let future: Vec<PathBuf> =
            (400..403_u32).map(|days| plant(&backups, now() + days * DAY)).collect();
        let yesterday = plant(&backups, now() - DAY);
        let newest = plant(&backups, now());
        assert_eq!(rotate(&backups, &newest, 2), 3);
        assert!(future.iter().all(|path| !path.exists()));
        assert!(yesterday.exists() && newest.exists());
    }

    /// Two windows opened together each write a backup before either rotates.
    #[test]
    fn two_windows_rotating_the_same_folder_leave_a_backup() {
        let (_dir, backups) = folder();
        let old = plant(&backups, now() - 9 * DAY);
        let first = plant(&backups, now() - Duration::from_secs(1));
        let second = plant(&backups, now());

        assert_eq!(rotate(&backups, &first, 1), 1);
        assert!(!old.exists());
        assert!(second.exists(), "a primeira janela não apaga o backup da segunda");
        assert_eq!(rotate(&backups, &second, 1), 1);
        assert!(second.exists());
    }

    #[test]
    fn rotation_leaves_every_other_name_folder_and_subfolder_alone() {
        let (dir, backups) = folder();
        let old = backups.path_at(now() - 90 * DAY);
        let old_name = old.file_name().unwrap().to_str().unwrap();
        let stem = old_name.strip_suffix(".zip").unwrap();
        let (head, _) = stem.split_at(stem.len() - "AAAAMMDD-HHMMSS".len());
        for name in [
            "aimob-backup-20200101-000000.zip".to_owned(),
            "aimob-pre-update-0.2.0-20200101-000000.zip".into(),
            "aimob-pre-restore-20200101-000000-0a1b2c3d.zip".into(),
            "aimob-periodic-20200101-000000.zip".into(),
            format!("{stem} (1).zip"),
            format!("{stem} - Copia.zip"),
            format!("copia-{old_name}"),
            format!("{old_name}.bak"),
            format!("{stem}.ZIP2"),
            stem.to_owned(),
            format!("{head}20201301-000000.zip"),
            format!("{head}20200101-240000.zip"),
            format!("{head}2020-101-000000.zip"),
            format!("{head}+0200101-000000.zip"),
        ] {
            fs::write(dir.path().join(name), b"do usuario").unwrap();
        }
        let subfolder = dir.path().join("sub");
        fs::create_dir(&subfolder).unwrap();
        fs::write(subfolder.join(old_name), b"do usuario").unwrap();
        // A folder with the very name of a periodic backup.
        fs::create_dir(&old).unwrap();
        fs::write(old.join("dentro.txt"), b"do usuario").unwrap();
        let before = names(dir.path());

        let newest = plant(&backups, now());
        assert_eq!(rotate(&backups, &newest, 1), 0);

        let mut after = names(dir.path());
        after.remove(newest.file_name().unwrap().to_str().unwrap());
        assert_eq!(after, before);
        assert!(subfolder.join(old_name).exists());
        assert!(old.join("dentro.txt").exists());
    }

    /// Creating a file link on Windows needs a privilege the machine may not grant; a junction
    /// does not, and it is a link with the name of a backup all the same.
    #[cfg(windows)]
    #[test]
    fn rotation_does_not_follow_a_link_with_the_name_of_a_backup() {
        let (dir, backups) = folder();
        let target = tempdir().unwrap();
        fs::write(target.path().join("dentro.txt"), b"do usuario").unwrap();
        let link = backups.path_at(now() - 90 * DAY);
        let made = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(&link)
            .arg(target.path())
            .output()
            .unwrap();
        assert!(made.status.success(), "mklink /J falhou");

        let newest = plant(&backups, now());
        assert_eq!(rotate(&backups, &newest, 1), 0);
        assert_eq!(names(dir.path()).len(), 2);
        assert!(target.path().join("dentro.txt").exists());
    }

    /// The share mode refuses the deletion, as a program that holds the file open does.
    #[cfg(windows)]
    #[test]
    fn a_backup_in_use_stays_and_the_next_rotation_takes_it() {
        use std::os::windows::fs::OpenOptionsExt;
        let (_dir, backups) = folder();
        let older = plant(&backups, now() - 3 * DAY);
        let in_use = plant(&backups, now() - 2 * DAY);
        let newest = plant(&backups, now());
        let handle = fs::OpenOptions::new().read(true).share_mode(0).open(&in_use).unwrap();

        assert_eq!(rotate(&backups, &newest, 1), 1);
        assert!(!older.exists());
        assert!(in_use.exists());

        drop(handle);
        assert_eq!(rotate(&backups, &newest, 1), 1);
        assert!(!in_use.exists());
        assert!(newest.exists());
    }
}
