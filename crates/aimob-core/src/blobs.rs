use crate::{
    CoreError, Result,
    models::Artifact,
    ports::{BlobKey, BlobStore},
};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};
use tempfile::NamedTempFile;

const ALLOWED_EXTENSIONS: &[&str] = &["pdf", "png", "jpg", "docx"];
const MAX_ARTIFACT_BYTES: usize = 100 * 1024 * 1024;

/// A temporary untouched for this long was left by a crash mid-write: no write of another
/// AIMOB process open at the same time lasts that long.
pub const ABANDONED_TEMPORARY_AGE: Duration = Duration::from_secs(24 * 60 * 60);

/// Computes lowercase hexadecimal SHA-256 for arbitrary bytes.
pub fn sha256_hex(bytes: &[u8]) -> String {
    aimob_engine::canonical::sha256_hex(bytes)
}

/// Content-addressed local filesystem blob store rooted under `<root>/sha256/`.
#[derive(Clone, Debug)]
pub struct LocalFsBlobStore {
    root: PathBuf,
}

impl LocalFsBlobStore {
    /// Opens or initializes a local blob store directory.
    pub fn new(root: impl Into<PathBuf>) -> Result<Self> {
        let root = root.into();
        fs::create_dir_all(root.join("sha256"))?;
        Ok(Self { root })
    }

    /// Returns the filesystem root directory of this blob store.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Removes the temporaries a crash left in the blob directory and returns how many went.
    /// Call it when the application opens, before any `put`: a temporary is any file whose
    /// name is not a blob's, and only one older than [`ABANDONED_TEMPORARY_AGE`] goes, so a
    /// write in progress in another open AIMOB stays. One failed removal does not stop the
    /// others; the first error is returned after all were tried.
    pub fn collect_abandoned_temporaries(&self) -> Result<usize> {
        self.collect_temporaries_with(SystemTime::now(), |path| fs::remove_file(path))
    }

    fn collect_temporaries_with(
        &self,
        now: SystemTime,
        remove: impl Fn(&Path) -> std::io::Result<()>,
    ) -> Result<usize> {
        let mut removed = 0;
        let mut first_error = None;
        for entry in fs::read_dir(self.root.join("sha256"))? {
            let entry = entry?;
            let metadata = entry.metadata()?;
            let is_blob = entry.file_name().to_str().and_then(parse_blob_file_name).is_some();
            if !metadata.is_file() || is_blob {
                continue;
            }
            // A modification time in the future reads as recent and stays.
            let age = now.duration_since(metadata.modified()?).unwrap_or_default();
            if age <= ABANDONED_TEMPORARY_AGE {
                continue;
            }
            match remove(&entry.path()) {
                Ok(()) => removed += 1,
                Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
                Err(err) => {
                    first_error.get_or_insert(err);
                }
            }
        }
        first_error.map_or(Ok(removed), |err| Err(err.into()))
    }
}

fn is_sha256_hex(digest: &str) -> bool {
    digest.len() == 64 && digest.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// Reads `<digest>.<extension>` back into a key; any other name (a temporary) is not a blob.
fn parse_blob_file_name(name: &str) -> Option<BlobKey> {
    let (digest, extension) = name.split_once('.')?;
    (is_sha256_hex(digest) && ALLOWED_EXTENSIONS.contains(&extension))
        .then(|| BlobKey { sha256: digest.to_owned(), extension: extension.to_owned() })
}

impl BlobStore for LocalFsBlobStore {
    fn put(&self, extension: &str, media_type: &str, bytes: &[u8]) -> Result<Artifact> {
        if bytes.is_empty() || bytes.len() > MAX_ARTIFACT_BYTES {
            return Err(CoreError::invalid("Tamanho de arquivo inválido."));
        }
        if !ALLOWED_EXTENSIONS.contains(&extension) {
            return Err(CoreError::invalid("Extensão de arquivo não suportada."));
        }
        let digest = sha256_hex(bytes);
        let relative_path = format!("sha256/{digest}.{extension}");
        let sha_dir = self.root.join("sha256");
        fs::create_dir_all(&sha_dir)?;
        let target = sha_dir.join(format!("{digest}.{extension}"));
        let artifact = Artifact {
            path: relative_path,
            sha256: digest,
            media_type: media_type.into(),
            size_bytes: bytes.len(),
        };

        if target.exists() {
            let existing = fs::read(&target)?;
            if existing != bytes {
                return Err(CoreError::integrity(
                    "Colisão de conteúdo no armazenamento local de arquivos.",
                ));
            }
            return Ok(artifact);
        }

        let mut temp = NamedTempFile::new_in(&sha_dir)?;
        temp.write_all(bytes)?;
        temp.as_file().sync_all()?;
        match temp.persist(&target) {
            Ok(_) => Ok(artifact),
            Err(err) if err.error.kind() == std::io::ErrorKind::AlreadyExists => {
                let existing = fs::read(&target)?;
                if existing != bytes {
                    return Err(CoreError::integrity(
                        "Colisão de conteúdo no armazenamento local de arquivos.",
                    ));
                }
                Ok(artifact)
            }
            Err(err) => Err(CoreError::storage(format!(
                "Não foi possível persistir o arquivo local: {}",
                err.error
            ))),
        }
    }

    fn get(&self, artifact: &Artifact) -> Result<Vec<u8>> {
        let extension = artifact
            .path
            .rsplit('.')
            .next()
            .ok_or_else(|| CoreError::invalid("Extensão do artefato ausente."))?;
        if !ALLOWED_EXTENSIONS.contains(&extension) {
            return Err(CoreError::invalid("Extensão de artefato inválida."));
        }
        if !is_sha256_hex(&artifact.sha256) {
            return Err(CoreError::invalid("Hash SHA-256 do artefato inválido."));
        }
        let expected_relative = format!("sha256/{}.{extension}", artifact.sha256);
        if artifact.path != expected_relative {
            return Err(CoreError::invalid("Caminho do artefato fora do escopo esperado."));
        }

        let target = self.root.join("sha256").join(format!("{}.{extension}", artifact.sha256));
        let bytes = match fs::read(&target) {
            Ok(bytes) => bytes,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                return Err(CoreError::not_found("Arquivo não encontrado no armazenamento local."));
            }
            Err(err) => return Err(err.into()),
        };

        if bytes.len() != artifact.size_bytes || sha256_hex(&bytes) != artifact.sha256 {
            return Err(CoreError::integrity("Integridade do arquivo local divergente."));
        }
        Ok(bytes)
    }

    fn list(&self) -> Result<Vec<BlobKey>> {
        let mut keys = Vec::new();
        for entry in fs::read_dir(self.root.join("sha256"))? {
            let entry = entry?;
            if entry.file_type()?.is_file()
                && let Some(key) = entry.file_name().to_str().and_then(parse_blob_file_name)
            {
                keys.push(key);
            }
        }
        keys.sort();
        Ok(keys)
    }

    fn remove(&self, key: &BlobKey) -> Result<()> {
        let name = format!("{}.{}", key.sha256, key.extension);
        if parse_blob_file_name(&name).is_none() {
            return Err(CoreError::invalid("Endereço de arquivo inválido."));
        }
        match fs::remove_file(self.root.join("sha256").join(name)) {
            Err(err) if err.kind() != std::io::ErrorKind::NotFound => Err(err.into()),
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DIGEST: &str = "9b5744046b6b39af46805c43a4ee0f9b696eee9d3eca56f6b74f9c9ad5d9c151";

    #[test]
    fn only_content_addressed_names_are_blobs() {
        assert_eq!(
            parse_blob_file_name(&format!("{DIGEST}.pdf")),
            Some(BlobKey { sha256: DIGEST.into(), extension: "pdf".into() })
        );
        for name in [
            ".tmpA1b2C3".to_owned(),
            format!("{DIGEST}.exe"),
            format!("{DIGEST}.pdf.part"),
            format!("{}.pdf", DIGEST.to_uppercase()),
            format!("{}.pdf", &DIGEST[1..]),
        ] {
            assert_eq!(parse_blob_file_name(&name), None, "{name}");
        }
    }

    #[test]
    /// Specific to this adapter: an in-flight temporary is neither listed nor removed. The port
    /// guarantees themselves are in the `BlobStore` conformance suite.
    fn list_skips_temporaries_and_remove_leaves_them() {
        let dir = tempfile::tempdir().expect("tempdir");
        let store = LocalFsBlobStore::new(dir.path()).expect("store");
        let stored = store.put("pdf", "application/pdf", b"%PDF-1.7").expect("put");
        fs::write(dir.path().join("sha256").join(".tmpEmCurso"), b"x").expect("temp");

        let keys = store.list().expect("list");
        assert_eq!(keys.len(), 1);
        assert_eq!(keys[0].sha256, stored.sha256);

        store.remove(&keys[0]).expect("remove");
        assert!(store.list().expect("list").is_empty());
        assert!(dir.path().join("sha256").join(".tmpEmCurso").exists());
    }

    fn age(path: &Path, age: Duration) {
        let file = fs::File::options().write(true).open(path).expect("open");
        file.set_modified(SystemTime::now() - age).expect("set mtime");
    }

    fn write_aged(path: &Path, by: Duration) {
        fs::write(path, b"x").expect("write");
        age(path, by);
    }

    #[test]
    fn opening_collects_old_temporaries_and_keeps_recent_ones_and_every_blob() {
        let dir = tempfile::tempdir().expect("tempdir");
        let store = LocalFsBlobStore::new(dir.path()).expect("store");
        let sha_dir = dir.path().join("sha256");
        let old_blob = store.put("pdf", "application/pdf", b"%PDF-1.7").expect("put");
        age(&dir.path().join(&old_blob.path), Duration::from_secs(30 * 24 * 3600));
        write_aged(&sha_dir.join(".tmpAbandonado"), Duration::from_secs(25 * 3600));
        write_aged(&sha_dir.join(format!("{DIGEST}.pdf.part")), Duration::from_secs(25 * 3600));
        write_aged(&sha_dir.join(".tmpEmCurso"), Duration::from_secs(3600));

        assert_eq!(store.collect_abandoned_temporaries().expect("collect"), 2);

        assert!(!sha_dir.join(".tmpAbandonado").exists());
        assert!(!sha_dir.join(format!("{DIGEST}.pdf.part")).exists());
        assert!(sha_dir.join(".tmpEmCurso").exists());
        assert_eq!(store.get(&old_blob).expect("blob intact"), b"%PDF-1.7");
    }

    #[test]
    fn collection_never_removes_a_blob_name_nor_a_directory() {
        let dir = tempfile::tempdir().expect("tempdir");
        let store = LocalFsBlobStore::new(dir.path()).expect("store");
        let sha_dir = dir.path().join("sha256");
        // A blob name is never a temporary, even with content that no longer matches it.
        write_aged(&sha_dir.join(format!("{DIGEST}.png")), Duration::from_secs(90 * 24 * 3600));
        fs::create_dir(sha_dir.join(".tmpPasta")).expect("dir");

        assert_eq!(store.collect_abandoned_temporaries().expect("collect"), 0);

        assert!(sha_dir.join(format!("{DIGEST}.png")).exists());
        assert!(sha_dir.join(".tmpPasta").is_dir());
    }

    #[test]
    fn a_failed_removal_does_not_stop_the_others_and_is_reported() {
        let dir = tempfile::tempdir().expect("tempdir");
        let store = LocalFsBlobStore::new(dir.path()).expect("store");
        let sha_dir = dir.path().join("sha256");
        write_aged(&sha_dir.join(".tmpA"), Duration::from_secs(25 * 3600));
        write_aged(&sha_dir.join(".tmpB"), Duration::from_secs(25 * 3600));

        let result = store.collect_temporaries_with(SystemTime::now(), |path| {
            if path.ends_with(".tmpA") {
                Err(std::io::Error::other("em uso"))
            } else {
                fs::remove_file(path)
            }
        });

        assert!(result.is_err());
        assert!(sha_dir.join(".tmpA").exists());
        assert!(!sha_dir.join(".tmpB").exists());
    }
}
