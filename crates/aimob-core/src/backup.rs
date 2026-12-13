//! Atomic local backup export and verified restore (`VACUUM INTO` + `blobs/` + SHA-256 manifest).

use crate::{
    CoreError, LocalFsBlobStore, Result, SqliteStore,
    blobs::sha256_hex,
    domain::Document,
    dossier::EvidenceReference,
    models::Artifact,
    ports::BlobStore,
    report_pdf::ReportPdf,
    sqlite::{ensure_supported_schema_version, read_schema_version},
};
use aimob_engine::report::docx::crc32;
use rusqlite::{Connection, OpenFlags};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{BufWriter, Write},
    path::{Path, PathBuf},
};
use tempfile::{NamedTempFile, TempDir, tempdir};
use uuid::Uuid;

/// Current backup archive format version.
pub const BACKUP_FORMAT_VERSION: u32 = 1;

const MANIFEST_ENTRY_NAME: &str = "manifest.json";
const DATABASE_ENTRY_NAME: &str = "aimob.db";
const BLOBS_ENTRY_PREFIX: &str = "blobs/";
const ALLOWED_BLOB_EXTENSIONS: &[&str] = &["pdf", "png", "jpg", "docx"];
const MAX_BACKUP_ZIP_BYTES: usize = 512 * 1024 * 1024;
const MAX_BACKUP_ENTRIES: usize = 50_000;
const SQLITE_MAGIC_HEADER: &[u8; 16] = b"SQLite format 3\0";

const REQUIRED_TABLES: &[&str] = &[
    "schema_migrations",
    "local_profile",
    "appraisals",
    "appraisal_revisions",
    "evidence_files",
    "executions",
    "framing_reviews",
    "decisions",
    "reports",
];

/// Classification of files stored inside a backup package manifest.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum BackupEntryKind {
    Database,
    Blob,
}

/// Verified file entry listed in `manifest.json`.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BackupFileEntry {
    pub path: String,
    pub kind: BackupEntryKind,
    pub sha256: String,
    pub size_bytes: usize,
}

/// Record counts captured at snapshot time for auditability and UI summaries.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BackupCounts {
    pub appraisals: usize,
    pub revisions: usize,
    pub executions: usize,
    pub framing_reviews: usize,
    pub decisions: usize,
    pub reports: usize,
    pub blobs: usize,
}

/// Canonical `manifest.json` embedded inside each AIMOB backup ZIP package.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BackupManifest {
    pub format_version: u32,
    pub app_version: String,
    /// Schema version of the packaged `aimob.db`; absent in packages written before #742, whose
    /// version is read from the database itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub schema_version: Option<i64>,
    pub created_at: String,
    pub files: Vec<BackupFileEntry>,
    pub counts: BackupCounts,
}

/// Summary returned after an atomic backup export.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BackupExportSummary {
    pub path: PathBuf,
    pub sha256: String,
    pub size_bytes: usize,
    pub manifest: BackupManifest,
}

/// Summary returned after a verified backup restore.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BackupRestoreSummary {
    pub source_path: PathBuf,
    pub safety_backup_path: Option<PathBuf>,
    pub manifest: BackupManifest,
}

struct DbInspection {
    counts: BackupCounts,
    artifacts: BTreeMap<String, Artifact>,
}

struct ValidatedBackup {
    manifest: BackupManifest,
    db_bytes: Vec<u8>,
    blobs: Vec<(String, Vec<u8>)>,
}

fn require_non_blank_path(path: &Path, message: &str) -> Result<()> {
    if path.as_os_str().is_empty() || path.to_string_lossy().trim().is_empty() {
        return Err(CoreError::invalid(message));
    }
    Ok(())
}

fn is_valid_sha256_hex(digest: &str) -> bool {
    digest.len() == 64 && digest.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn validate_artifact_descriptor(artifact: &Artifact) -> Result<()> {
    let ext = artifact
        .path
        .rsplit('.')
        .next()
        .ok_or_else(|| CoreError::integrity("Extensão do artefato ausente."))?;
    if !ALLOWED_BLOB_EXTENSIONS.contains(&ext) {
        return Err(CoreError::integrity("Extensão de artefato não suportada."));
    }
    if !is_valid_sha256_hex(&artifact.sha256) {
        return Err(CoreError::integrity("Hash SHA-256 do artefato inválido."));
    }
    if artifact.size_bytes == 0 {
        return Err(CoreError::integrity("Tamanho do artefato inválido."));
    }
    let expected = format!("sha256/{}.{ext}", artifact.sha256);
    if artifact.path != expected {
        return Err(CoreError::integrity("Caminho do artefato inconsistente com o hash."));
    }
    Ok(())
}

fn record_artifact(artifacts: &mut BTreeMap<String, Artifact>, artifact: Artifact) -> Result<()> {
    validate_artifact_descriptor(&artifact)?;
    if let Some(existing) = artifacts.get(&artifact.path) {
        if existing.sha256 != artifact.sha256 || existing.size_bytes != artifact.size_bytes {
            return Err(CoreError::integrity(format!(
                "Referência conflitante para o arquivo {}.",
                artifact.path
            )));
        }
        return Ok(());
    }
    artifacts.insert(artifact.path.clone(), artifact);
    Ok(())
}

fn inspect_sqlite_connection(conn: &Connection) -> Result<DbInspection> {
    let mut integrity_stmt = conn.prepare("PRAGMA integrity_check")?;
    let integrity_rows = integrity_stmt
        .query_map([], |row| row.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    if integrity_rows.as_slice() != ["ok"] {
        return Err(CoreError::integrity(format!(
            "Verificação de integridade do banco SQLite falhou: {}",
            integrity_rows.join("; ")
        )));
    }

    let mut fk_stmt = conn.prepare("PRAGMA foreign_key_check")?;
    let mut fk_rows = fk_stmt.query([])?;
    if fk_rows.next()?.is_some() {
        return Err(CoreError::integrity(
            "O banco SQLite possui referências de chave estrangeira inválidas.",
        ));
    }

    let mut tables_stmt = conn.prepare("SELECT name FROM sqlite_master WHERE type = 'table'")?;
    let tables = tables_stmt
        .query_map([], |row| row.get::<_, String>(0))?
        .collect::<rusqlite::Result<BTreeSet<_>>>()?;
    for required in REQUIRED_TABLES {
        if !tables.contains(*required) {
            return Err(CoreError::integrity(format!(
                "Tabela obrigatória ausente no banco do backup: {required}."
            )));
        }
    }

    let count_table = |table: &str| -> Result<usize> {
        let sql = format!("SELECT COUNT(*) FROM {table}");
        let count: i64 = conn.query_row(&sql, [], |row| row.get(0))?;
        usize::try_from(count)
            .map_err(|_| CoreError::integrity("Contagem de registros inválida no banco local."))
    };

    let mut artifacts = BTreeMap::new();

    {
        let mut stmt = conn.prepare("SELECT reference FROM evidence_files")?;
        let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
        for row in rows {
            let raw = row?;
            let reference: EvidenceReference = serde_json::from_str(&raw)
                .map_err(|_| CoreError::integrity("Registro de evidência corrompido no banco."))?;
            record_artifact(&mut artifacts, reference.artifact)?;
        }
    }

    for sql in ["SELECT document FROM appraisals", "SELECT document FROM appraisal_revisions"] {
        let mut stmt = conn.prepare(sql)?;
        let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
        for row in rows {
            let raw = row?;
            let doc: Document = serde_json::from_str(&raw)
                .map_err(|_| CoreError::integrity("Documento de avaliação corrompido no banco."))?;
            for evidence in doc.evidence {
                record_artifact(&mut artifacts, evidence.artifact)?;
            }
        }
    }

    {
        let mut stmt = conn.prepare("SELECT artifact FROM reports WHERE artifact IS NOT NULL")?;
        let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
        for row in rows {
            let raw = row?;
            let artifact: Artifact = serde_json::from_str(&raw)
                .map_err(|_| CoreError::integrity("Metadado de laudo corrompido no banco."))?;
            record_artifact(&mut artifacts, artifact)?;
        }
    }

    // Derived report PDFs (#746); packages written before schema v5 have no such table.
    if tables.contains("report_pdfs") {
        let mut stmt = conn.prepare("SELECT pdf_sha256, pdf_size_bytes FROM report_pdfs")?;
        let rows =
            stmt.query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?)))?;
        for row in rows {
            let (sha256, size) = row?;
            let size = usize::try_from(size).map_err(|_| {
                CoreError::integrity("Metadado de PDF do laudo corrompido no banco.")
            })?;
            record_artifact(&mut artifacts, ReportPdf::pdf_artifact(sha256, size))?;
        }
    }

    // Factor evidence memories (F5, #707); packages written before schema v6 have no such table.
    if tables.contains("factor_documents") {
        let mut stmt = conn.prepare("SELECT artifact FROM factor_documents")?;
        let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
        for row in rows {
            let raw = row?;
            let artifact: Artifact = serde_json::from_str(&raw).map_err(|_| {
                CoreError::integrity("Metadado de memória de fatores corrompido no banco.")
            })?;
            record_artifact(&mut artifacts, artifact)?;
        }
    }

    let counts = BackupCounts {
        appraisals: count_table("appraisals")?,
        revisions: count_table("appraisal_revisions")?,
        executions: count_table("executions")?,
        framing_reviews: count_table("framing_reviews")?,
        decisions: count_table("decisions")?,
        reports: count_table("reports")?,
        blobs: artifacts.len(),
    };

    Ok(DbInspection { counts, artifacts })
}

fn validate_zip_entry_name(name: &str) -> Result<()> {
    if name.is_empty()
        || name.starts_with('/')
        || name.starts_with('\\')
        || name.ends_with('/')
        || name.contains('\\')
        || name.contains(':')
        || name.chars().any(|ch| ch.is_control())
    {
        return Err(CoreError::integrity(format!(
            "Entrada ZIP com caminho inseguro ou inválido: {name}"
        )));
    }
    for segment in name.split('/') {
        if segment.is_empty() || segment == "." || segment == ".." {
            return Err(CoreError::integrity(format!(
                "Entrada ZIP com travessia de diretório ou segmento inválido: {name}"
            )));
        }
    }
    Ok(())
}

fn write_slice_hashed<W: Write>(
    writer: &mut W,
    hasher: &mut Sha256,
    total_written: &mut usize,
    slice: &[u8],
) -> Result<()> {
    writer.write_all(slice)?;
    hasher.update(slice);
    *total_written = total_written
        .checked_add(slice.len())
        .ok_or_else(|| CoreError::storage("Tamanho do arquivo ZIP excedeu o limite suportado."))?;
    Ok(())
}

const ZIP_LOCAL_HEADER_BYTES: usize = 30;
const ZIP_CENTRAL_RECORD_BYTES: usize = 46;
const ZIP_END_RECORD_BYTES: usize = 22;

/// Bytes of the ZIP that [`write_zip_atomically`] writes for `entries`: per entry a local header
/// plus name and data and a central record plus name, then the end record. Saturates instead of
/// overflowing, which any limit then refuses.
fn zip_package_size(entries: &[(&str, &[u8])]) -> usize {
    entries.iter().fold(ZIP_END_RECORD_BYTES, |total, (name, data)| {
        total
            .saturating_add(ZIP_LOCAL_HEADER_BYTES + ZIP_CENTRAL_RECORD_BYTES)
            .saturating_add(name.len().saturating_mul(2))
            .saturating_add(data.len())
    })
}

pub(crate) fn write_zip_atomically(
    destination: &Path,
    entries: &[(&str, &[u8])],
) -> Result<(PathBuf, String, usize)> {
    require_non_blank_path(destination, "Informe o caminho de destino para exportar o backup.")?;
    let final_path = if destination.extension().is_none() {
        destination.with_extension("zip")
    } else {
        destination.to_path_buf()
    };
    if destination.is_dir() || final_path.is_dir() {
        return Err(CoreError::invalid(
            "O destino selecionado é uma pasta; informe um arquivo .zip.",
        ));
    }

    let mut sorted = entries.to_vec();
    sorted.sort_by(|a, b| a.0.cmp(b.0));

    let entry_count = u16::try_from(sorted.len())
        .map_err(|_| CoreError::invalid("Quantidade de arquivos excede o limite do pacote ZIP."))?;
    let mut seen = BTreeSet::new();
    for (name, _) in &sorted {
        validate_zip_entry_name(name)?;
        if !seen.insert(*name) {
            return Err(CoreError::invalid(format!("Entrada duplicada no pacote ZIP: {name}")));
        }
    }

    let parent = match final_path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    };
    fs::create_dir_all(parent)?;

    let temp = NamedTempFile::new_in(parent)?;
    let mut hasher = Sha256::new();
    let mut total_written: usize = 0;
    let mut central_directory = Vec::new();

    {
        let mut writer = BufWriter::new(temp.as_file());
        for (name, data) in &sorted {
            let name_bytes = name.as_bytes();
            let name_len = u16::try_from(name_bytes.len())
                .map_err(|_| CoreError::invalid("Nome de arquivo muito longo para ZIP."))?;
            let data_len = u32::try_from(data.len())
                .map_err(|_| CoreError::invalid("Arquivo grande demais para pacote ZIP padrão."))?;
            let local_header_offset = u32::try_from(total_written)
                .map_err(|_| CoreError::invalid("Pacote ZIP excede o limite de 4 GiB."))?;
            let data_crc = crc32(data);
            let utf8_flag: u16 = 0x0800;

            let mut local_header = Vec::with_capacity(ZIP_LOCAL_HEADER_BYTES + name_bytes.len());
            local_header.extend_from_slice(&0x04034b50u32.to_le_bytes());
            local_header.extend_from_slice(&20u16.to_le_bytes());
            local_header.extend_from_slice(&utf8_flag.to_le_bytes());
            local_header.extend_from_slice(&0u16.to_le_bytes());
            local_header.extend_from_slice(&0u16.to_le_bytes());
            local_header.extend_from_slice(&0x0021u16.to_le_bytes());
            local_header.extend_from_slice(&data_crc.to_le_bytes());
            local_header.extend_from_slice(&data_len.to_le_bytes());
            local_header.extend_from_slice(&data_len.to_le_bytes());
            local_header.extend_from_slice(&name_len.to_le_bytes());
            local_header.extend_from_slice(&0u16.to_le_bytes());
            local_header.extend_from_slice(name_bytes);

            write_slice_hashed(&mut writer, &mut hasher, &mut total_written, &local_header)?;
            write_slice_hashed(&mut writer, &mut hasher, &mut total_written, data)?;

            central_directory.extend_from_slice(&0x02014b50u32.to_le_bytes());
            central_directory.extend_from_slice(&20u16.to_le_bytes());
            central_directory.extend_from_slice(&20u16.to_le_bytes());
            central_directory.extend_from_slice(&utf8_flag.to_le_bytes());
            central_directory.extend_from_slice(&0u16.to_le_bytes());
            central_directory.extend_from_slice(&0u16.to_le_bytes());
            central_directory.extend_from_slice(&0x0021u16.to_le_bytes());
            central_directory.extend_from_slice(&data_crc.to_le_bytes());
            central_directory.extend_from_slice(&data_len.to_le_bytes());
            central_directory.extend_from_slice(&data_len.to_le_bytes());
            central_directory.extend_from_slice(&name_len.to_le_bytes());
            central_directory.extend_from_slice(&0u16.to_le_bytes());
            central_directory.extend_from_slice(&0u16.to_le_bytes());
            central_directory.extend_from_slice(&0u16.to_le_bytes());
            central_directory.extend_from_slice(&0u16.to_le_bytes());
            central_directory.extend_from_slice(&0u32.to_le_bytes());
            central_directory.extend_from_slice(&local_header_offset.to_le_bytes());
            central_directory.extend_from_slice(name_bytes);
        }

        let central_dir_offset = u32::try_from(total_written)
            .map_err(|_| CoreError::invalid("Pacote ZIP excede o limite de 4 GiB."))?;
        let central_dir_size = u32::try_from(central_directory.len())
            .map_err(|_| CoreError::invalid("Diretório central ZIP excede o limite."))?;

        write_slice_hashed(&mut writer, &mut hasher, &mut total_written, &central_directory)?;

        let mut eocd = Vec::with_capacity(ZIP_END_RECORD_BYTES);
        eocd.extend_from_slice(&0x06054b50u32.to_le_bytes());
        eocd.extend_from_slice(&0u16.to_le_bytes());
        eocd.extend_from_slice(&0u16.to_le_bytes());
        eocd.extend_from_slice(&entry_count.to_le_bytes());
        eocd.extend_from_slice(&entry_count.to_le_bytes());
        eocd.extend_from_slice(&central_dir_size.to_le_bytes());
        eocd.extend_from_slice(&central_dir_offset.to_le_bytes());
        eocd.extend_from_slice(&0u16.to_le_bytes());
        write_slice_hashed(&mut writer, &mut hasher, &mut total_written, &eocd)?;
        writer.flush()?;
    }
    // The backup export refuses a package by this measure before writing; it must stay exact.
    debug_assert_eq!(total_written, zip_package_size(entries));

    temp.as_file().sync_all()?;
    temp.persist(&final_path).map_err(|err| {
        CoreError::storage(format!("Não foi possível gravar o arquivo de backup: {}", err.error))
    })?;
    let zip_sha256 = aimob_engine::canonical::hex(&hasher.finalize());
    Ok((final_path, zip_sha256, total_written))
}

fn read_u16_le(bytes: &[u8], offset: usize) -> Result<u16> {
    let slice = bytes
        .get(offset..offset + 2)
        .ok_or_else(|| CoreError::integrity("Arquivo ZIP truncado."))?;
    Ok(u16::from_le_bytes([slice[0], slice[1]]))
}

fn read_u32_le(bytes: &[u8], offset: usize) -> Result<u32> {
    let slice = bytes
        .get(offset..offset + 4)
        .ok_or_else(|| CoreError::integrity("Arquivo ZIP truncado."))?;
    Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn read_zip_entries(bytes: &[u8]) -> Result<BTreeMap<String, Vec<u8>>> {
    if bytes.len() < 22 || bytes.len() > MAX_BACKUP_ZIP_BYTES {
        return Err(CoreError::integrity("Tamanho do arquivo ZIP de backup inválido."));
    }

    let search_start = bytes.len().saturating_sub(65_557);
    let mut eocd_idx = None;
    for i in (search_start..=bytes.len() - 22).rev() {
        if bytes[i..i + 4] == [0x50, 0x4b, 0x05, 0x06] {
            let comment_len = usize::from(read_u16_le(bytes, i + 20)?);
            if i + 22 + comment_len == bytes.len() {
                eocd_idx = Some(i);
                break;
            }
        }
    }

    let eocd_idx =
        eocd_idx.ok_or_else(|| CoreError::integrity("Arquivo ZIP inválido: EOCD ausente."))?;
    let disk_number = read_u16_le(bytes, eocd_idx + 4)?;
    let cd_disk = read_u16_le(bytes, eocd_idx + 6)?;
    let disk_entries = usize::from(read_u16_le(bytes, eocd_idx + 8)?);
    let total_entries = usize::from(read_u16_le(bytes, eocd_idx + 10)?);
    if disk_number != 0 || cd_disk != 0 || disk_entries != total_entries {
        return Err(CoreError::integrity("Pacote ZIP multi-disco não é suportado."));
    }
    if total_entries > MAX_BACKUP_ENTRIES {
        return Err(CoreError::integrity("Pacote ZIP excede o máximo de entradas permitido."));
    }

    let cd_size = usize::try_from(read_u32_le(bytes, eocd_idx + 12)?)
        .map_err(|_| CoreError::integrity("Tamanho do diretório central inválido."))?;
    let cd_offset = usize::try_from(read_u32_le(bytes, eocd_idx + 16)?)
        .map_err(|_| CoreError::integrity("Deslocamento do diretório central inválido."))?;
    let cd_end = cd_offset
        .checked_add(cd_size)
        .ok_or_else(|| CoreError::integrity("Diretório central ZIP inválido."))?;
    if cd_end != eocd_idx {
        return Err(CoreError::integrity("Diretório central ZIP corrompido ou truncado."));
    }

    let mut entries = BTreeMap::new();
    let mut cursor = cd_offset;
    for _ in 0..total_entries {
        if cursor + 46 > cd_end || read_u32_le(bytes, cursor)? != 0x02014b50 {
            return Err(CoreError::integrity("Entrada de diretório central ZIP inválida."));
        }

        let flags = read_u16_le(bytes, cursor + 8)?;
        let compression = read_u16_le(bytes, cursor + 10)?;
        if flags & 0x0001 != 0 || flags & 0x0008 != 0 {
            return Err(CoreError::integrity(
                "Pacote ZIP criptografado ou com descritor de dados não é suportado.",
            ));
        }
        if compression != 0 {
            return Err(CoreError::integrity(
                "Método de compressão ZIP não suportado no backup (esperado STORE).",
            ));
        }

        let expected_crc = read_u32_le(bytes, cursor + 16)?;
        let comp_size = usize::try_from(read_u32_le(bytes, cursor + 20)?)
            .map_err(|_| CoreError::integrity("Tamanho comprimido inválido no ZIP."))?;
        let uncomp_size = usize::try_from(read_u32_le(bytes, cursor + 24)?)
            .map_err(|_| CoreError::integrity("Tamanho descomprimido inválido no ZIP."))?;
        if comp_size != uncomp_size {
            return Err(CoreError::integrity("Entrada STORE com tamanhos divergentes no ZIP."));
        }

        let name_len = usize::from(read_u16_le(bytes, cursor + 28)?);
        let extra_len = usize::from(read_u16_le(bytes, cursor + 30)?);
        let comment_len = usize::from(read_u16_le(bytes, cursor + 32)?);
        let local_offset = usize::try_from(read_u32_le(bytes, cursor + 42)?)
            .map_err(|_| CoreError::integrity("Deslocamento local ZIP inválido."))?;

        let name_start = cursor + 46;
        let name_end = name_start
            .checked_add(name_len)
            .ok_or_else(|| CoreError::integrity("Nome de entrada ZIP inválido."))?;
        let next_cursor = name_end
            .checked_add(extra_len)
            .and_then(|v| v.checked_add(comment_len))
            .ok_or_else(|| CoreError::integrity("Metadados de entrada ZIP inválidos."))?;
        if next_cursor > cd_end {
            return Err(CoreError::integrity("Entrada de diretório central ZIP truncada."));
        }

        let name = std::str::from_utf8(&bytes[name_start..name_end])
            .map_err(|_| CoreError::integrity("Nome de arquivo no ZIP não é UTF-8 válido."))?;
        validate_zip_entry_name(name)?;
        if entries.contains_key(name) {
            return Err(CoreError::integrity(format!(
                "Entrada duplicada encontrada no pacote ZIP: {name}"
            )));
        }

        let local_header_min_end = local_offset
            .checked_add(30)
            .ok_or_else(|| CoreError::integrity("Cabeçalho local ZIP inválido."))?;
        if local_header_min_end > cd_offset || read_u32_le(bytes, local_offset)? != 0x04034b50 {
            return Err(CoreError::integrity("Cabeçalho local ZIP inválido ou ausente."));
        }
        if read_u16_le(bytes, local_offset + 8)? != 0 {
            return Err(CoreError::integrity("Compressão local divergente no pacote ZIP."));
        }
        let local_name_len = usize::from(read_u16_le(bytes, local_offset + 26)?);
        let local_extra_len = usize::from(read_u16_le(bytes, local_offset + 28)?);
        let local_name_start = local_offset + 30;
        let local_name_end = local_name_start
            .checked_add(local_name_len)
            .ok_or_else(|| CoreError::integrity("Nome local ZIP inválido."))?;
        let data_start = local_name_end
            .checked_add(local_extra_len)
            .ok_or_else(|| CoreError::integrity("Cabeçalho local ZIP corrompido."))?;
        let data_end = data_start
            .checked_add(comp_size)
            .ok_or_else(|| CoreError::integrity("Dados de entrada ZIP corrompidos."))?;
        if data_end > cd_offset {
            return Err(CoreError::integrity("Conteúdo da entrada ZIP ultrapassa os limites."));
        }
        if &bytes[local_name_start..local_name_end] != name.as_bytes() {
            return Err(CoreError::integrity(
                "Nome no cabeçalho local diverge do diretório central ZIP.",
            ));
        }

        let payload = &bytes[data_start..data_end];
        if crc32(payload) != expected_crc {
            return Err(CoreError::integrity(format!(
                "CRC-32 divergente para a entrada ZIP {name}."
            )));
        }

        entries.insert(name.to_string(), payload.to_vec());
        cursor = next_cursor;
    }

    if cursor != cd_end {
        return Err(CoreError::integrity("Diretório central ZIP possui bytes não indexados."));
    }

    Ok(entries)
}

fn validate_blob_zip_entry_path(entry_path: &str) -> Result<&str> {
    let rel = entry_path.strip_prefix(BLOBS_ENTRY_PREFIX).ok_or_else(|| {
        CoreError::integrity(format!("Caminho de blob inválido no manifesto: {entry_path}"))
    })?;
    let rest = rel.strip_prefix("sha256/").ok_or_else(|| {
        CoreError::integrity(format!("Blob fora de blobs/sha256/ no manifesto: {entry_path}"))
    })?;
    let (digest, ext) = rest.split_once('.').ok_or_else(|| {
        CoreError::integrity(format!("Nome de blob sem extensão no manifesto: {entry_path}"))
    })?;
    if !is_valid_sha256_hex(digest) || !ALLOWED_BLOB_EXTENSIONS.contains(&ext) {
        return Err(CoreError::integrity(format!(
            "Identificador ou extensão de blob inválido no manifesto: {entry_path}"
        )));
    }
    Ok(digest)
}

/// The packaged database is the authority on its schema version: a newer one is refused, and a
/// manifest that declares another version is treated as tampered.
fn check_packaged_schema_version(conn: &Connection, declared: Option<i64>) -> Result<()> {
    let actual = read_schema_version(conn)?;
    ensure_supported_schema_version(actual)?;
    if declared.is_some() && declared != actual {
        return Err(CoreError::integrity(
            "Versão de esquema registrada no manifesto diverge do banco contido no backup.",
        ));
    }
    Ok(())
}

fn validate_backup_archive(source: &Path) -> Result<ValidatedBackup> {
    require_non_blank_path(source, "Informe o caminho do arquivo de backup para restauração.")?;
    let metadata = match fs::metadata(source) {
        Ok(meta) => meta,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            return Err(CoreError::not_found(
                "Arquivo de backup não encontrado no caminho informado.",
            ));
        }
        Err(err) => return Err(err.into()),
    };
    if !metadata.is_file() {
        return Err(CoreError::invalid("O caminho de backup selecionado não é um arquivo."));
    }
    if metadata.len() == 0 || metadata.len() > MAX_BACKUP_ZIP_BYTES as u64 {
        return Err(CoreError::integrity("Arquivo de backup vazio ou acima do limite permitido."));
    }

    let zip_bytes = fs::read(source)?;
    let mut entries = read_zip_entries(&zip_bytes)?;

    let manifest_bytes = entries.remove(MANIFEST_ENTRY_NAME).ok_or_else(|| {
        CoreError::integrity("Manifesto manifest.json ausente no pacote de backup.")
    })?;
    let manifest: BackupManifest = serde_json::from_slice(&manifest_bytes)
        .map_err(|_| CoreError::integrity("Manifesto manifest.json inválido ou incompatível."))?;

    if manifest.format_version != BACKUP_FORMAT_VERSION {
        return Err(CoreError::integrity(format!(
            "Versão do formato de backup não suportada: {}.",
            manifest.format_version
        )));
    }

    let mut seen_manifest_paths = BTreeSet::new();
    let mut db_bytes: Option<Vec<u8>> = None;
    let mut blobs = Vec::new();
    let mut blob_hashes = BTreeMap::new();

    for entry in &manifest.files {
        validate_zip_entry_name(&entry.path)?;
        if !seen_manifest_paths.insert(entry.path.clone()) {
            return Err(CoreError::integrity(format!(
                "Entrada duplicada no manifesto do backup: {}",
                entry.path
            )));
        }
        let payload = entries.remove(&entry.path).ok_or_else(|| {
            CoreError::integrity(format!(
                "Arquivo listado no manifesto ausente no ZIP: {}",
                entry.path
            ))
        })?;
        if payload.len() != entry.size_bytes {
            return Err(CoreError::integrity(format!(
                "Tamanho divergente para {} no pacote de backup.",
                entry.path
            )));
        }
        let actual_sha256 = sha256_hex(&payload);
        if actual_sha256 != entry.sha256 {
            return Err(CoreError::integrity(format!(
                "Hash SHA-256 divergente para {} no pacote de backup.",
                entry.path
            )));
        }

        match entry.kind {
            BackupEntryKind::Database => {
                if entry.path != DATABASE_ENTRY_NAME || db_bytes.is_some() {
                    return Err(CoreError::integrity(
                        "O manifesto do backup deve conter exatamente um banco aimob.db.",
                    ));
                }
                db_bytes = Some(payload);
            }
            BackupEntryKind::Blob => {
                let expected_digest = validate_blob_zip_entry_path(&entry.path)?;
                if actual_sha256 != expected_digest {
                    return Err(CoreError::integrity(format!(
                        "Hash do blob {} diverge do nome endereçado por conteúdo.",
                        entry.path
                    )));
                }
                let rel_blob_path = entry
                    .path
                    .strip_prefix(BLOBS_ENTRY_PREFIX)
                    .expect("validated prefix")
                    .to_string();
                blob_hashes.insert(rel_blob_path.clone(), (actual_sha256, payload.len()));
                blobs.push((rel_blob_path, payload));
            }
        }
    }

    if !entries.is_empty() {
        let extra_names = entries.keys().cloned().collect::<Vec<_>>().join(", ");
        return Err(CoreError::integrity(format!(
            "O pacote de backup contém arquivos não declarados no manifesto: {extra_names}."
        )));
    }

    let db_bytes = db_bytes.ok_or_else(|| {
        CoreError::integrity("Banco aimob.db ausente no manifesto do pacote de backup.")
    })?;
    if !db_bytes.starts_with(SQLITE_MAGIC_HEADER) {
        return Err(CoreError::integrity(
            "Arquivo aimob.db do backup não é um banco SQLite válido.",
        ));
    }

    let inspect_dir = tempdir()?;
    let inspect_db_path = inspect_dir.path().join(DATABASE_ENTRY_NAME);
    fs::write(&inspect_db_path, &db_bytes)?;
    let inspection = {
        let conn = Connection::open_with_flags(&inspect_db_path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        check_packaged_schema_version(&conn, manifest.schema_version)?;
        inspect_sqlite_connection(&conn)?
    };

    if inspection.counts != manifest.counts {
        return Err(CoreError::integrity(
            "Contagens registradas no manifesto divergem do banco contido no backup.",
        ));
    }

    for (rel_path, artifact) in &inspection.artifacts {
        let Some((blob_sha, blob_size)) = blob_hashes.get(rel_path) else {
            return Err(CoreError::integrity(format!(
                "Blob referenciado pelo banco ausente no pacote de backup: {rel_path}."
            )));
        };
        if blob_sha != &artifact.sha256 || *blob_size != artifact.size_bytes {
            return Err(CoreError::integrity(format!(
                "Metadados do blob {rel_path} divergem do banco do backup."
            )));
        }
    }
    if blob_hashes.len() != inspection.artifacts.len() {
        return Err(CoreError::integrity(
            "O pacote de backup contém blobs não referenciados pelo banco restaurado.",
        ));
    }

    Ok(ValidatedBackup { manifest, db_bytes, blobs })
}

fn write_blob_atomically(sha_dir: &Path, target: &Path, bytes: &[u8]) -> Result<()> {
    if target.exists() {
        let existing = fs::read(target)?;
        if existing == bytes {
            return Ok(());
        }
        return Err(CoreError::integrity(
            "Colisão de conteúdo ao restaurar arquivo no armazenamento local.",
        ));
    }
    let mut temp = NamedTempFile::new_in(sha_dir)?;
    temp.write_all(bytes)?;
    temp.as_file().sync_all()?;
    match temp.persist(target) {
        Ok(_) => Ok(()),
        Err(err) if err.error.kind() == std::io::ErrorKind::AlreadyExists => {
            let existing = fs::read(target)?;
            if existing == bytes {
                Ok(())
            } else {
                Err(CoreError::integrity(
                    "Colisão de conteúdo ao restaurar arquivo no armazenamento local.",
                ))
            }
        }
        Err(err) => Err(CoreError::storage(format!(
            "Não foi possível gravar o arquivo restaurado: {}",
            err.error
        ))),
    }
}

/// Consistent `VACUUM INTO` copy of the local database, inspected read-only; `dir` owns the copy.
struct DatabaseSnapshot {
    dir: TempDir,
    path: PathBuf,
    schema_version: Option<i64>,
    inspection: DbInspection,
}

fn take_database_snapshot(store: &SqliteStore) -> Result<DatabaseSnapshot> {
    let dir = tempdir()?;
    let path = dir.path().join(DATABASE_ENTRY_NAME);
    store.vacuum_into(&path)?;
    let (schema_version, inspection) = {
        let conn = Connection::open_with_flags(&path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        (read_schema_version(&conn)?, inspect_sqlite_connection(&conn)?)
    };
    Ok(DatabaseSnapshot { dir, path, schema_version, inspection })
}

/// Schema version and record counts of the local database, read from a verified snapshot so the
/// live connection is never inspected in place. Carries no record content.
pub(crate) fn database_census(store: &SqliteStore) -> Result<(Option<i64>, BackupCounts)> {
    let snapshot = take_database_snapshot(store)?;
    Ok((snapshot.schema_version, snapshot.inspection.counts))
}

/// Default suggested `.zip` filename for local backup exports.
pub fn default_backup_filename() -> String {
    let stamp = crate::calendar::now_file_stamp();
    format!("aimob-backup-{stamp}.zip")
}

/// Everything a backup package carries, read from the local state and not written yet.
pub(crate) struct BackupContents {
    manifest: BackupManifest,
    db_bytes: Vec<u8>,
    blobs: Vec<(String, Vec<u8>)>,
}

/// Reads a consistent SQLite snapshot (`VACUUM INTO`) and the `blobs/` it references.
pub(crate) fn read_contents(
    store: &SqliteStore,
    blobs: &LocalFsBlobStore,
) -> Result<BackupContents> {
    let DatabaseSnapshot { dir: _snapshot_dir, path: snapshot_path, schema_version, inspection } =
        take_database_snapshot(store)?;
    let db_bytes = fs::read(&snapshot_path)?;
    let db_sha256 = sha256_hex(&db_bytes);

    let mut files = vec![BackupFileEntry {
        path: DATABASE_ENTRY_NAME.to_string(),
        kind: BackupEntryKind::Database,
        sha256: db_sha256,
        size_bytes: db_bytes.len(),
    }];
    let mut blob_entries: Vec<(String, Vec<u8>)> = Vec::with_capacity(inspection.artifacts.len());

    for (rel_path, artifact) in &inspection.artifacts {
        let bytes = blobs.get(artifact)?;
        let zip_path = format!("{BLOBS_ENTRY_PREFIX}{rel_path}");
        files.push(BackupFileEntry {
            path: zip_path.clone(),
            kind: BackupEntryKind::Blob,
            sha256: artifact.sha256.clone(),
            size_bytes: bytes.len(),
        });
        blob_entries.push((zip_path, bytes));
    }

    let manifest = BackupManifest {
        format_version: BACKUP_FORMAT_VERSION,
        app_version: crate::version::APP_VERSION.to_string(),
        schema_version,
        created_at: crate::calendar::now_rfc3339(),
        files,
        counts: inspection.counts,
    };
    Ok(BackupContents { manifest, db_bytes, blobs: blob_entries })
}

impl BackupContents {
    /// Writes the package, `manifest.json` included, into a ZIP file. A package larger than
    /// the restore accepts is refused before anything reaches the destination.
    pub(crate) fn write_to(self, destination: &Path) -> Result<BackupExportSummary> {
        self.write_within(destination, MAX_BACKUP_ZIP_BYTES)
    }

    fn write_within(&self, destination: &Path, limit: usize) -> Result<BackupExportSummary> {
        let manifest_bytes = self.manifest_bytes()?;
        let zip_inputs = self.zip_inputs(&manifest_bytes);
        let size = zip_package_size(&zip_inputs);
        if size > limit {
            return Err(CoreError::invalid(format!(
                "O pacote de backup do acervo atual teria {}, acima do limite de {} que a restauração aceita, e não foi gravado.",
                format_mib(size),
                format_mib(limit)
            )));
        }
        let (path, sha256, size_bytes) = write_zip_atomically(destination, &zip_inputs)?;
        Ok(BackupExportSummary { path, sha256, size_bytes, manifest: self.manifest.clone() })
    }

    #[cfg(test)]
    fn package_size(&self) -> Result<usize> {
        let manifest_bytes = self.manifest_bytes()?;
        Ok(zip_package_size(&self.zip_inputs(&manifest_bytes)))
    }

    fn manifest_bytes(&self) -> Result<Vec<u8>> {
        Ok(serde_json::to_vec_pretty(&self.manifest)?)
    }

    fn zip_inputs<'a>(&'a self, manifest_bytes: &'a [u8]) -> Vec<(&'a str, &'a [u8])> {
        let mut zip_inputs: Vec<(&str, &[u8])> = Vec::with_capacity(2 + self.blobs.len());
        zip_inputs.push((MANIFEST_ENTRY_NAME, manifest_bytes));
        zip_inputs.push((DATABASE_ENTRY_NAME, &self.db_bytes));
        for (zip_path, bytes) in &self.blobs {
            zip_inputs.push((zip_path.as_str(), bytes.as_slice()));
        }
        zip_inputs
    }
}

/// Size in mebibytes with one decimal comma, rounded up so that a package above the limit
/// never reads as equal to it.
fn format_mib(bytes: usize) -> String {
    let tenths = (bytes as f64 * 10.0 / (1024.0 * 1024.0)).ceil();
    format!("{:.1} MiB", tenths / 10.0).replace('.', ",")
}

/// Reads and verifies a backup archive without modifying local application state.
pub fn inspect_backup(source: &Path) -> Result<BackupManifest> {
    Ok(validate_backup_archive(source)?.manifest)
}

/// Validates a backup archive completely, creates a safety backup if requested, and restores SQLite + blobs atomically.
pub(crate) fn restore_backup(
    store: &SqliteStore,
    blobs: &LocalFsBlobStore,
    source: &Path,
    safety_backup_dir: Option<&Path>,
) -> Result<BackupRestoreSummary> {
    if store.path().is_none() {
        return Err(CoreError::invalid(
            "Restauração de backup requer banco SQLite persistido em arquivo.",
        ));
    }

    let validated = validate_backup_archive(source)?;

    let safety_backup_path = if let Some(dir) = safety_backup_dir {
        require_non_blank_path(dir, "Diretório de backup de segurança inválido.")?;
        fs::create_dir_all(dir)?;
        let stamp = crate::calendar::now_file_stamp();
        let short_id: String = Uuid::new_v4().to_string().chars().take(8).collect();
        let safety_target = dir.join(format!("aimob-pre-restore-{stamp}-{short_id}.zip"));
        let safety = read_contents(store, blobs)?.write_to(&safety_target)?;
        Some(safety.path)
    } else {
        None
    };

    let sha_dir = blobs.root().join("sha256");
    fs::create_dir_all(&sha_dir)?;

    let mut expected_blob_filenames = BTreeSet::new();
    for (rel_blob_path, bytes) in &validated.blobs {
        let filename = rel_blob_path
            .strip_prefix("sha256/")
            .ok_or_else(|| CoreError::integrity("Caminho de blob restaurado inválido."))?;
        let target = sha_dir.join(filename);
        write_blob_atomically(&sha_dir, &target, bytes)?;
        expected_blob_filenames.insert(filename.to_string());
    }

    let staged_dir = tempdir()?;
    let staged_db_path = staged_dir.path().join(DATABASE_ENTRY_NAME);
    {
        let mut staged_file = fs::File::create(&staged_db_path)?;
        staged_file.write_all(&validated.db_bytes)?;
        staged_file.sync_all()?;
    }

    store.replace_database_from_file(&staged_db_path)?;

    if let Ok(dir_entries) = fs::read_dir(&sha_dir) {
        for entry in dir_entries.flatten() {
            let path = entry.path();
            if path.is_file()
                && let Some(name) = path.file_name().and_then(|s| s.to_str())
                && !expected_blob_filenames.contains(name)
            {
                let _ = fs::remove_file(path);
            }
        }
    }

    Ok(BackupRestoreSummary {
        source_path: source.to_path_buf(),
        safety_backup_path,
        manifest: validated.manifest,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn contents_with_blob(dir: &Path, blob_bytes: usize) -> BackupContents {
        let store = SqliteStore::open(dir.join("aimob.db")).expect("open sqlite");
        let blobs = LocalFsBlobStore::new(dir.join("blobs")).expect("open blobs");
        let mut contents = read_contents(&store, &blobs).expect("read contents");
        // An extra entry stands in for a large collection without populating a case; the
        // manifest does not cite it, so only a package without one passes `inspect_backup`.
        if blob_bytes > 0 {
            contents.blobs.push(("blobs/extra.bin".to_string(), vec![7u8; blob_bytes]));
        }
        contents
    }

    fn file_names(dir: &Path) -> BTreeSet<String> {
        fs::read_dir(dir)
            .map(|entries| {
                entries.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect()
            })
            .unwrap_or_default()
    }

    #[test]
    fn the_measured_size_is_the_size_the_writer_writes() {
        let work = tempdir().unwrap();
        let contents = contents_with_blob(work.path(), 1024);
        let out = tempdir().unwrap();
        let summary = contents.write_within(&out.path().join("a.zip"), usize::MAX).unwrap();
        assert_eq!(contents.package_size().unwrap(), summary.size_bytes);
        assert_eq!(fs::metadata(&summary.path).unwrap().len(), summary.size_bytes as u64);
    }

    #[test]
    fn export_refuses_a_package_above_the_limit_and_leaves_no_file() {
        let work = tempdir().unwrap();
        let contents = contents_with_blob(work.path(), 1024 * 1024 + 1);
        let size = contents.package_size().unwrap();
        let limit = 1024 * 1024;
        let out = tempdir().unwrap();

        let error = contents.write_within(&out.path().join("backup.zip"), limit).unwrap_err();

        let message = error.to_string();
        assert!(message.contains("não foi gravado"), "{message}");
        assert!(message.contains(&format_mib(size)), "{message}");
        assert!(message.contains(&format_mib(limit)), "{message}");
        assert!(file_names(out.path()).is_empty(), "nenhum arquivo, nem temporário");
    }

    #[test]
    fn a_package_exactly_at_the_limit_is_written_and_one_byte_less_refuses_it() {
        let work = tempdir().unwrap();
        let contents = contents_with_blob(work.path(), 0);
        let size = contents.package_size().unwrap();
        let out = tempdir().unwrap();

        assert!(contents.write_within(&out.path().join("under.zip"), size - 1).is_err());
        let summary = contents.write_within(&out.path().join("at.zip"), size).unwrap();

        assert_eq!(summary.size_bytes, size);
        inspect_backup(&summary.path).expect("o pacote gravado é aceito pela leitura");
    }

    #[test]
    fn a_package_one_byte_above_the_limit_never_reads_as_equal_to_it() {
        assert_eq!(format_mib(MAX_BACKUP_ZIP_BYTES), "512,0 MiB");
        assert_eq!(format_mib(MAX_BACKUP_ZIP_BYTES + 1), "512,1 MiB");
    }
}
