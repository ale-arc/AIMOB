use crate::error::{DesktopError, DesktopResult};
use aimob_core::{BackupManifest, diagnostics::DiagnosticManifest};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;
use uuid::Uuid;

/// Upper bound mirrored from `aimob_core::service` to avoid reading oversized files into memory.
pub const MAX_EVIDENCE_BYTES: usize = 19 * 1024 * 1024;
const MAX_FILENAME_STEM_CHARS: usize = 80;

/// Descriptor of a locally materialized, SHA-256 verified file opened in the default system viewer.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct OpenedFile {
    pub path: String,
    pub file_name: String,
    pub media_type: String,
    pub sha256: String,
    pub size_bytes: usize,
}

/// Result returned by `export_report_docx` indicating completion or user cancellation.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ExportReportResult {
    pub exported: bool,
    pub path: Option<String>,
    pub sha256: String,
    pub size_bytes: usize,
}

/// Result returned by `export_backup` indicating completion or user cancellation.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ExportBackupResult {
    pub exported: bool,
    pub path: Option<String>,
    pub sha256: String,
    pub size_bytes: usize,
    pub manifest: Option<BackupManifest>,
}

/// Result returned by `export_diagnostic` indicating completion or user cancellation.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ExportDiagnosticResult {
    pub exported: bool,
    pub path: Option<String>,
    pub size_bytes: usize,
    pub manifest: Option<DiagnosticManifest>,
}

/// Result returned by `inspect_backup`: the verified package contents shown before restoring.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct InspectBackupResult {
    pub selected: bool,
    pub source_path: Option<String>,
    pub manifest: Option<BackupManifest>,
}

/// Result returned by `restore_backup` indicating completion or user cancellation.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RestoreBackupResult {
    pub restored: bool,
    pub source_path: Option<String>,
    pub safety_backup_path: Option<String>,
    pub manifest: Option<BackupManifest>,
}

pub(crate) fn require_non_blank_path(path: &Path, message: &str) -> DesktopResult<()> {
    if path.as_os_str().is_empty() || path.to_string_lossy().trim().is_empty() {
        return Err(DesktopError::invalid(message));
    }
    Ok(())
}

fn read_bounded_with_limit_message(
    path: &Path,
    max_bytes: usize,
    size_error: &str,
) -> DesktopResult<Vec<u8>> {
    require_non_blank_path(path, "Informe o caminho do arquivo de evidência.")?;
    let metadata = match fs::metadata(path) {
        Ok(meta) => meta,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            return Err(DesktopError::not_found(
                "Arquivo de evidência não encontrado no caminho informado.",
            ));
        }
        Err(err) => return Err(err.into()),
    };
    if !metadata.is_file() {
        return Err(DesktopError::invalid("O caminho selecionado não é um arquivo válido."));
    }
    if metadata.len() == 0 || metadata.len() > max_bytes as u64 {
        return Err(DesktopError::invalid(size_error));
    }

    let file = fs::File::open(path)?;
    let mut bytes = Vec::with_capacity(metadata.len() as usize);
    file.take((max_bytes + 1) as u64).read_to_end(&mut bytes)?;
    if bytes.is_empty() || bytes.len() > max_bytes {
        return Err(DesktopError::invalid(size_error));
    }
    Ok(bytes)
}

/// Reads a regular file from disk enforcing non-empty contents and `max_bytes` upper bound.
pub fn read_bounded_file(path: &Path, max_bytes: usize) -> DesktopResult<Vec<u8>> {
    let limit_msg = format!("Arquivo vazio ou maior que {max_bytes} bytes.");
    read_bounded_with_limit_message(path, max_bytes, &limit_msg)
}

/// Reads an evidence file from disk bounded to the 19 MB limit before passing it to `aimob-core`.
pub fn read_evidence_file(path: &Path) -> DesktopResult<Vec<u8>> {
    read_bounded_with_limit_message(path, MAX_EVIDENCE_BYTES, "Arquivo vazio ou maior que 19 MB.")
}

/// Maps an allowlisted media type to its canonical safe file extension.
pub fn verified_extension(media_type: &str) -> DesktopResult<&'static str> {
    match media_type {
        "application/pdf" => Ok("pdf"),
        "image/png" => Ok("png"),
        "image/jpeg" => Ok("jpg"),
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document" => Ok("docx"),
        // veraPDF validation report of a PDF/A (#48).
        "application/json" => Ok("json"),
        _ => Err(DesktopError::invalid("Tipo de arquivo não suportado para abertura local.")),
    }
}

fn is_windows_reserved_name(stem: &str) -> bool {
    let head = stem.split('.').next().unwrap_or(stem);
    matches!(
        head.to_ascii_uppercase().as_str(),
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
    )
}

/// Sanitizes an arbitrary file name into a safe cross-platform stem without directory segments or extension.
pub fn sanitize_file_stem(raw_name: &str, fallback: &str) -> String {
    let basename = raw_name.split(['/', '\\']).rfind(|segment| !segment.is_empty()).unwrap_or("");
    let without_ext = match basename.rfind('.') {
        Some(0) => &basename[1..],
        Some(idx) => &basename[..idx],
        None => basename,
    };

    let cleaned: String = without_ext
        .chars()
        .map(|ch| {
            if ch.is_control() || matches!(ch, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')
            {
                '_'
            } else {
                ch
            }
        })
        .collect();

    let mut stem = cleaned.trim_matches(|ch: char| ch.is_whitespace() || ch == '.').to_string();
    if stem.chars().count() > MAX_FILENAME_STEM_CHARS {
        stem = stem.chars().take(MAX_FILENAME_STEM_CHARS).collect();
        stem = stem.trim_matches(|ch: char| ch.is_whitespace() || ch == '.').to_string();
    }
    if stem.is_empty() {
        return fallback.to_string();
    }
    if is_windows_reserved_name(&stem) {
        return format!("arquivo-{stem}");
    }
    stem
}

/// Builds the default suggested `.docx` filename for native Save As dialogs.
pub fn default_report_filename(report_id: Uuid) -> String {
    let prefix: String = report_id.to_string().chars().take(8).collect();
    format!("aimob-laudo-{prefix}.docx")
}

fn is_valid_sha256_hex(digest: &str) -> bool {
    digest.len() == 64 && digest.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn matches_existing_bytes(path: &Path, bytes: &[u8]) -> bool {
    path.exists() && fs::read(path).ok().as_deref() == Some(bytes)
}

fn write_atomic_bytes(dir: &Path, target: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut temp = NamedTempFile::new_in(dir)?;
    temp.write_all(bytes)?;
    temp.as_file().sync_all()?;
    temp.persist(target).map_err(|err| err.error)?;
    Ok(())
}

/// Materializes verified bytes into a content-addressed preview cache ready for system launch.
pub fn materialize_preview_file(
    preview_root: &Path,
    category: &str,
    sha256: &str,
    display_name: &str,
    media_type: &str,
    bytes: &[u8],
) -> DesktopResult<OpenedFile> {
    if category.is_empty()
        || !category.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
    {
        return Err(DesktopError::invalid("Categoria de arquivo de visualização inválida."));
    }
    if !is_valid_sha256_hex(sha256) {
        return Err(DesktopError::integrity("Hash SHA-256 inválido para visualização local."));
    }
    if bytes.is_empty() {
        return Err(DesktopError::integrity("Arquivo vazio para visualização local."));
    }

    let ext = verified_extension(media_type)?;
    let stem = sanitize_file_stem(display_name, "documento");
    let file_name = format!("{stem}.{ext}");

    let primary_dir = preview_root.join(category).join(sha256);
    fs::create_dir_all(&primary_dir)?;
    let primary_target = primary_dir.join(&file_name);

    let to_opened = |path: PathBuf| OpenedFile {
        path: path.to_string_lossy().into_owned(),
        file_name: file_name.clone(),
        media_type: media_type.to_string(),
        sha256: sha256.to_string(),
        size_bytes: bytes.len(),
    };

    if matches_existing_bytes(&primary_target, bytes) {
        return Ok(to_opened(primary_target));
    }

    match write_atomic_bytes(&primary_dir, &primary_target, bytes) {
        Ok(()) => Ok(to_opened(primary_target)),
        Err(primary_err) => {
            if matches_existing_bytes(&primary_target, bytes) {
                return Ok(to_opened(primary_target));
            }
            let fallback_dir =
                preview_root.join(category).join(format!("{sha256}-{}", Uuid::new_v4()));
            fs::create_dir_all(&fallback_dir)?;
            let fallback_target = fallback_dir.join(&file_name);
            write_atomic_bytes(&fallback_dir, &fallback_target, bytes).map_err(|_| {
                DesktopError::io(format!(
                    "Não foi possível preparar o arquivo para visualização: {primary_err}"
                ))
            })?;
            Ok(to_opened(fallback_target))
        }
    }
}

/// Atomically writes validated DOCX bytes to `destination`, appending `.docx` when omitted.
pub fn write_exported_docx(destination: &Path, bytes: &[u8]) -> DesktopResult<PathBuf> {
    require_non_blank_path(destination, "Informe o caminho de destino para exportar o laudo.")?;
    if bytes.is_empty() {
        return Err(DesktopError::integrity("Conteúdo DOCX vazio para exportação."));
    }

    let final_path = if destination.extension().is_none() {
        destination.with_extension("docx")
    } else {
        destination.to_path_buf()
    };
    if destination.is_dir() || final_path.is_dir() {
        return Err(DesktopError::invalid(
            "O destino selecionado é uma pasta; informe um arquivo .docx.",
        ));
    }

    let parent = match final_path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    };
    fs::create_dir_all(parent)?;
    write_atomic_bytes(parent, &final_path, bytes)?;
    Ok(final_path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn sanitize_file_stem_guards_control_chars_length_and_reserved_names() {
        assert_eq!(sanitize_file_stem("laudo\x00\nfinal.docx", "laudo"), "laudo__final");
        assert_eq!(sanitize_file_stem("aux.extra.pdf", "evidencia"), "arquivo-aux.extra");
        assert_eq!(sanitize_file_stem("LPT1.png", "evidencia"), "arquivo-LPT1");
        let long = format!("{}.pdf", "a".repeat(120));
        assert_eq!(sanitize_file_stem(&long, "evidencia").chars().count(), MAX_FILENAME_STEM_CHARS);
    }

    #[test]
    fn read_bounded_file_rejects_directories_empty_and_oversized_files() {
        let dir = tempdir().expect("tempdir");
        assert_eq!(
            read_bounded_file(dir.path(), MAX_EVIDENCE_BYTES).expect_err("dir rejected").code,
            crate::error::ErrorCode::Invalid
        );

        let empty_file = dir.path().join("empty.pdf");
        fs::write(&empty_file, b"").expect("write empty");
        assert_eq!(
            read_bounded_file(&empty_file, MAX_EVIDENCE_BYTES).expect_err("empty rejected").code,
            crate::error::ErrorCode::Invalid
        );

        let large_file = dir.path().join("oversized.pdf");
        fs::write(&large_file, vec![b'x'; 32]).expect("write sample");
        let err = read_bounded_file(&large_file, 16).expect_err("oversized rejected");
        assert_eq!(err.code, crate::error::ErrorCode::Invalid);
        assert!(err.message.contains("16 bytes"));
        assert_eq!(read_bounded_file(&large_file, 32).expect("exact limit").len(), 32);
    }

    #[test]
    fn write_exported_docx_rejects_blank_or_directory_destination() {
        let dir = tempdir().expect("tempdir");
        assert_eq!(
            write_exported_docx(Path::new("   "), b"PK\x03\x04").expect_err("blank").code,
            crate::error::ErrorCode::Invalid
        );
        assert_eq!(
            write_exported_docx(dir.path(), b"PK\x03\x04").expect_err("dir").code,
            crate::error::ErrorCode::Invalid
        );
    }
}
