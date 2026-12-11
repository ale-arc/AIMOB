//! Preparation is read-only. Confirmation replays exactly the hashed proposal.
use crate::{
    CoreError, Result,
    domain::{Comparable, Document, justification},
};
use aimob_engine::canonical::canonical_hash;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};

mod duplicates;
mod mapping;

pub use mapping::{ColumnMapping, Mapping, MetadataField, PER_COLUMN, StateEncoding, Target};

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Merge,
    Replace,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ImportInput {
    pub csv: String,
    pub mapping: Mapping,
    pub mode: Mode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<ImportSource>,
}

/// Origin of the imported table: the file, its SHA-256 and the chosen sheet.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ImportSource {
    pub file_name: String,
    pub file_sha256: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sheet: Option<String>,
}

/// Provenance of a confirmed import, kept in the document of the revision it created.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SampleImportRecord {
    pub proposal_hash: String,
    pub mode: Mode,
    pub mapping: Mapping,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<ImportSource>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Decision {
    pub id: String,
    /// State and justification: required when the row has a conflict or lacks its reason.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub choice: Option<Choice>,
    /// Keep or discard a row whose values repeat another element under a different ID.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duplicate: Option<DuplicateChoice>,
    pub justification: String,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Choice {
    Local,
    Incoming,
}

#[derive(Clone, Copy, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DuplicateChoice {
    Keep,
    Discard,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Counts {
    pub preserved: usize,
    pub active: usize,
    pub excluded: usize,
    pub unresolved: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportRow {
    pub line: usize,
    pub incoming: Comparable,
    pub current: Option<Comparable>,
    pub incoming_state: Option<bool>,
    pub conflict: bool,
    pub missing_original_reason: bool,
    pub issue: Option<String>,
    /// Element with the same values in every mapped variable and a different ID.
    pub duplicate_of: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    pub hash: String,
    pub before: Counts,
    pub after: Counts,
    pub rows: Vec<ImportRow>,
    pub new_ids: Vec<String>,
    pub changed_ids: Vec<String>,
    pub removed_ids: Vec<String>,
    pub missing_original_reason_ids: Vec<String>,
    pub can_confirm: bool,
    pub blocking_issues: Vec<String>,
}

fn counts(sample: &[Comparable]) -> Counts {
    let excluded = sample.iter().filter(|row| row.excluded).count();
    Counts { preserved: sample.len(), active: sample.len() - excluded, excluded, unresolved: 0 }
}

fn parse_preview(document: &Document, input: &ImportInput) -> Result<Preview> {
    validate_source(input.source.as_ref())?;
    let records = csv_records(&input.csv)?;
    let headers = &records[0].1;
    let columns = mapping::resolve(document, &input.mapping, headers)?;
    let id_column = columns.id;
    let state_column = columns.state;
    let reason_column = columns.justification;
    let existing: BTreeMap<_, _> =
        document.sample.iter().map(|row| (row.id.as_str(), row)).collect();
    let mut ids = BTreeSet::new();
    let mut rows = Vec::new();
    let mut new_ids = Vec::new();
    let mut changed_ids = Vec::new();
    let mut missing_original_reason_ids = Vec::new();
    for (line, cells) in records.iter().skip(1) {
        if cells.len() != headers.len() {
            return Err(CoreError::invalid(format!(
                "Quantidade de colunas inválida na linha {line}."
            )));
        }
        let id = &cells[id_column];
        if id.is_empty() || !ids.insert(id.clone()) {
            return Err(CoreError::invalid(format!(
                "Identificador vazio ou repetido na linha {line}: {id}"
            )));
        }
        let current = existing.get(id.as_str()).copied();
        let mut values = BTreeMap::new();
        let mut text_values = BTreeMap::new();
        // Text columns are read as text; numeric ones keep the decimal reading.
        for &(index, variable) in &columns.variables {
            if variable.representation == "text" {
                if !cells[index].is_empty() {
                    text_values.insert(variable.key.clone(), cells[index].clone());
                }
            } else {
                values.insert(variable.key.clone(), decimal(&cells[index], *line)?);
            }
        }
        let metadata = |field: MetadataField| {
            columns
                .metadata
                .get(&field)
                .map(|&index| cells[index].clone())
                .filter(|value| !value.is_empty())
        };
        let incoming_state = match state_column {
            None => Some(current.is_some_and(|row| row.excluded)),
            Some(index) => match (input.mapping.state_encoding, cells[index].as_str()) {
                (StateEncoding::Canonical, "false" | "active") | (StateEncoding::Asterisk, "") => {
                    Some(false)
                }
                (StateEncoding::Canonical, "true" | "excluded")
                | (StateEncoding::Asterisk, "*") => Some(true),
                _ => None,
            },
        };
        let original_reason = reason_column.map(|index| cells[index].clone()).unwrap_or_default();
        let reason = if state_column.is_none() {
            current.map(|row| row.justification.clone()).unwrap_or_default()
        } else {
            original_reason
        };
        let incoming = Comparable {
            id: id.clone(),
            values,
            text_values,
            excluded: incoming_state.unwrap_or(false),
            justification: reason.clone(),
            source: metadata(MetadataField::Source).unwrap_or_default(),
            collected_at: metadata(MetadataField::CollectedAt),
            data_nature: metadata(MetadataField::DataNature),
            // Without a mapped address column, keep what the element already has.
            address: metadata(MetadataField::Address)
                .or_else(|| current.and_then(|row| row.address.clone())),
            observed_locally: current.is_some_and(|row| row.observed_locally),
            photo_evidence_ids: current
                .map(|row| row.photo_evidence_ids.clone())
                .unwrap_or_default(),
            // A origem de saneamento só sobrevive se a exclusão e a sua justificativa não mudaram.
            sanitation: current
                .filter(|row| {
                    row.excluded && incoming_state.unwrap_or(false) && row.justification == reason
                })
                .and_then(|row| row.sanitation.clone()),
        };
        if let Some(date) = &incoming.collected_at {
            crate::dossier::date(date).map_err(|_| {
                CoreError::invalid(format!("Data de coleta inválida na linha {line}."))
            })?;
        }
        if incoming.data_nature.as_deref().is_some_and(|nature| {
            !["offer", "transaction", "assessment", "other"].contains(&nature)
        }) {
            return Err(CoreError::invalid(format!("Natureza do dado inválida na linha {line}.")));
        }
        let conflict = current.is_some_and(|row| {
            row.excluded != incoming.excluded || row.justification != incoming.justification
        });
        let missing_original_reason =
            state_column.is_some() && incoming.excluded && incoming.justification.trim().is_empty();
        if missing_original_reason {
            missing_original_reason_ids.push(id.clone());
        }
        if let Some(current) = current {
            if serde_json::to_value(current)? != serde_json::to_value(&incoming)? {
                changed_ids.push(id.clone());
            }
        } else {
            new_ids.push(id.clone());
        }
        let issue = if incoming_state.is_none() {
            Some(format!(
                "Estado desconhecido na linha {line}: {}",
                cells[state_column.expect("mapped state")]
            ))
        } else if incoming.excluded
            && !missing_original_reason
            && justification(&incoming.justification).is_err()
        {
            Some(format!(
                "Justificativa original inválida na linha {line}; corrija a fonte antes de confirmar."
            ))
        } else {
            None
        };
        rows.push(ImportRow {
            line: *line,
            incoming,
            current: current.cloned(),
            incoming_state,
            conflict,
            missing_original_reason,
            issue,
            duplicate_of: None,
        });
    }
    let remaining: Vec<_> = match input.mode {
        Mode::Merge => document.sample.iter().filter(|row| !ids.contains(&row.id)).collect(),
        Mode::Replace => Vec::new(),
    };
    let mapped: Vec<_> = columns.variables.iter().map(|&(_, variable)| variable).collect();
    duplicates::mark(&mut rows, &remaining, &mapped);
    let removed_ids = if matches!(input.mode, Mode::Replace) {
        document
            .sample
            .iter()
            .filter(|row| !ids.contains(&row.id))
            .map(|row| row.id.clone())
            .collect()
    } else {
        Vec::new()
    };
    let mut projected: Vec<_> = rows.iter().map(|row| row.incoming.clone()).collect();
    if matches!(input.mode, Mode::Merge) {
        projected.extend(document.sample.iter().filter(|row| !ids.contains(&row.id)).cloned());
    }
    if projected.len() > 20000 {
        return Err(CoreError::invalid("Amostra excede 20000 elementos."));
    }
    let mut after = counts(&projected);
    after.unresolved = rows.iter().filter(|row| row.incoming_state.is_none()).count();
    after.active -= after.unresolved;
    let hash = canonical_hash(&json!({"document":document,"input":input}))
        .map_err(|_| CoreError::invalid("Proposta não canonicalizável."))?;
    Ok(Preview {
        hash,
        before: counts(&document.sample),
        after,
        rows,
        new_ids,
        changed_ids,
        removed_ids,
        missing_original_reason_ids,
        can_confirm: false,
        blocking_issues: columns.unit_issues,
    })
}

fn validate_source(source: Option<&ImportSource>) -> Result<()> {
    let Some(source) = source else { return Ok(()) };
    let text = |value: &str, max: usize| {
        (1..=max).contains(&value.trim().chars().count()) && !value.chars().any(char::is_control)
    };
    if !text(&source.file_name, 255)
        || source.sheet.as_deref().is_some_and(|sheet| !text(sheet, 100))
        || source.file_sha256.len() != 64
        || !source.file_sha256.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
    {
        return Err(CoreError::invalid("Origem da importação inválida: arquivo, hash ou aba."));
    }
    Ok(())
}

/// Validates the provenance records kept in the document.
pub(crate) fn validate_records(records: &[SampleImportRecord]) -> Result<()> {
    if records.len() > 10_000
        || records.iter().any(|record| {
            record.proposal_hash.len() != 64 || validate_source(record.source.as_ref()).is_err()
        })
    {
        return Err(CoreError::invalid("Registro de importação da amostra inválido."));
    }
    Ok(())
}

/// Headers of the table, as the import reads them; they identify a memorized mapping.
pub fn headers(csv: &str) -> Result<Vec<String>> {
    Ok(csv_records(csv)?.swap_remove(0).1)
}

/// Prepares an initial read-only import preview without decisions.
pub fn prepare(document: &Document, input: &ImportInput) -> Result<Preview> {
    review(document, input, &[], "")
}

fn resolve(
    document: &Document,
    input: &ImportInput,
    decisions: &[Decision],
    reason: &str,
) -> Result<(Preview, Document)> {
    let mut preview = parse_preview(document, input)?;
    if let Err(error) = justification(reason) {
        preview.blocking_issues.push(format!("Justificativa da importação: {error}"));
    }
    let row_ids: BTreeSet<_> = preview.rows.iter().map(|row| row.incoming.id.as_str()).collect();
    let mut by_id = BTreeMap::new();
    for decision in decisions {
        if !row_ids.contains(decision.id.as_str())
            || by_id.insert(decision.id.as_str(), decision).is_some()
        {
            return Err(CoreError::invalid("Decisão repetida ou sem elemento na importação."));
        }
        if decision.choice.is_none() && decision.duplicate.is_none() {
            return Err(CoreError::invalid(format!(
                "Decisão sem escolha para o elemento {}.",
                decision.id
            )));
        }
    }
    preview.hash = canonical_hash(
        &json!({"document":document,"input":input,"decisions":by_id,"justification":reason}),
    )
    .map_err(|_| CoreError::invalid("Proposta não canonicalizável."))?;
    let mut imported = document.clone();
    imported.sample.clear();
    preview.changed_ids.clear();
    let mut discarded = BTreeSet::new();
    for row in &preview.rows {
        let decision = by_id.get(row.incoming.id.as_str()).copied();
        let duplicate = decision.and_then(|decision| decision.duplicate);
        match (&row.duplicate_of, duplicate) {
            (Some(other), None) => preview.blocking_issues.push(format!(
                "O elemento {} (linha {}) tem os mesmos valores de {other} nas variáveis mapeadas; \
                 decida mantê-lo ou descartá-lo, com justificativa.",
                row.incoming.id, row.line
            )),
            (None, Some(_)) => {
                return Err(CoreError::invalid(format!(
                    "O elemento {} não repete outro; a decisão de duplicata não se aplica.",
                    row.incoming.id
                )));
            }
            _ => {}
        }
        if let Some(decision) = decision
            && let Err(error) = justification(&decision.justification)
        {
            preview.blocking_issues.push(format!(
                "Decisão do elemento {} (linha {}): {error}",
                row.incoming.id, row.line
            ));
        }
        if duplicate == Some(DuplicateChoice::Discard) {
            discarded.insert(row.incoming.id.as_str());
            continue;
        }
        if let Some(issue) = &row.issue {
            preview.blocking_issues.push(issue.clone());
        }
        let decision = decision.filter(|decision| decision.choice.is_some());
        if (row.conflict || row.missing_original_reason) && decision.is_none() {
            preview.blocking_issues.push(format!(
                "Decida o estado e a justificativa do elemento {} (linha {}).",
                row.incoming.id, row.line
            ));
        }
        let mut comparable = row.incoming.clone();
        match decision.and_then(|decision| decision.choice) {
            Some(Choice::Local) => {
                let current = row
                    .current
                    .as_ref()
                    .ok_or_else(|| CoreError::invalid("Elemento novo não possui decisão local."))?;
                comparable.excluded = current.excluded;
                comparable.justification = current.justification.clone();
                comparable.sanitation = current.sanitation.clone();
            }
            Some(Choice::Incoming) if row.missing_original_reason => {
                comparable.justification = format!(
                    "Justificativa original indisponível. Transcrição/reprodução: {}",
                    decision.expect("decision").justification
                );
            }
            _ => {}
        }
        if comparable.excluded
            && !comparable.justification.trim().is_empty()
            && let Err(error) = justification(&comparable.justification)
        {
            preview.blocking_issues.push(format!(
                "Justificativa resultante do elemento {} (linha {}): {error}",
                row.incoming.id, row.line
            ));
        }
        if let Some(current) = &row.current
            && serde_json::to_value(current)? != serde_json::to_value(&comparable)?
        {
            preview.changed_ids.push(comparable.id.clone());
        }
        imported.sample.push(comparable);
    }
    let ids: BTreeSet<_> = imported.sample.iter().map(|row| row.id.clone()).collect();
    match input.mode {
        Mode::Merge => imported
            .sample
            .extend(document.sample.iter().filter(|row| !ids.contains(&row.id)).cloned()),
        Mode::Replace => {
            preview.removed_ids = document
                .sample
                .iter()
                .filter(|row| !ids.contains(&row.id))
                .map(|row| row.id.clone())
                .collect();
        }
    }
    let unknown: BTreeSet<_> = preview
        .rows
        .iter()
        .filter(|row| row.incoming_state.is_none())
        .map(|row| row.incoming.id.as_str())
        .filter(|id| !discarded.contains(id))
        .collect();
    // A discarded duplicate is not imported, so it is neither new nor pending a reason.
    preview.new_ids.retain(|id| !discarded.contains(id.as_str()));
    preview.missing_original_reason_ids.retain(|id| !discarded.contains(id.as_str()));
    preview.after = Counts {
        preserved: imported.sample.len(),
        active: imported
            .sample
            .iter()
            .filter(|row| !row.excluded && !unknown.contains(row.id.as_str()))
            .count(),
        excluded: imported
            .sample
            .iter()
            .filter(|row| row.excluded && !unknown.contains(row.id.as_str()))
            .count(),
        unresolved: unknown.len(),
    };
    if preview.blocking_issues.is_empty()
        && let Err(error) = imported.validate()
    {
        preview.blocking_issues.push(error.to_string());
    }
    preview.can_confirm = preview.blocking_issues.is_empty();
    Ok((preview, imported))
}

/// Evaluates an import proposal with user decisions without mutating the document.
pub fn review(
    document: &Document,
    input: &ImportInput,
    decisions: &[Decision],
    reason: &str,
) -> Result<Preview> {
    resolve(document, input, decisions, reason).map(|(preview, _)| preview)
}

/// Replays the hashed import proposal and returns the updated document when confirmable.
pub fn confirm(
    document: &Document,
    input: &ImportInput,
    preview_hash: &str,
    decisions: &[Decision],
    reason: &str,
) -> Result<Document> {
    let (preview, mut imported) = resolve(document, input, decisions, reason)?;
    if preview.hash != preview_hash {
        return Err(CoreError::conflict("A prévia mudou. Prepare novamente antes de confirmar."));
    }
    if !preview.can_confirm {
        return Err(CoreError::invalid(preview.blocking_issues.join(" ")));
    }
    imported.sample_imports.push(SampleImportRecord {
        proposal_hash: preview.hash,
        mode: input.mode,
        mapping: input.mapping.with_effective_units(document),
        source: input.source.clone(),
    });
    Ok(imported)
}

fn decimal(text: &str, line: usize) -> Result<f64> {
    crate::pt_br_decimal::number(text)
        .map_err(|reason| CoreError::invalid(format!("Linha {line}: {reason}")))
}

fn csv_records(text: &str) -> Result<Vec<(usize, Vec<String>)>> {
    if text.len() > 8 * 1024 * 1024 {
        return Err(CoreError::invalid("Importação excede 8 MiB."));
    }
    let text = text.trim_start_matches('\u{feff}');
    let delimiter =
        if text.lines().next().is_some_and(|line| line.contains(';')) { ';' } else { ',' };
    let mut chars = text.chars().peekable();
    let mut quoted = false;
    let mut cell = String::new();
    let mut cells = Vec::new();
    let mut records = Vec::new();
    let mut line = 1;
    let mut start_line = 1;
    while let Some(ch) = chars.next() {
        match ch {
            '"' if quoted && chars.peek() == Some(&'"') => {
                cell.push('"');
                chars.next();
            }
            '"' => quoted = !quoted,
            ch if ch == delimiter && !quoted => {
                cells.push(cell.trim().into());
                cell.clear();
            }
            '\n' if !quoted => {
                cells.push(cell.trim().into());
                cell.clear();
                if cells.iter().any(|cell: &String| !cell.is_empty()) {
                    records.push((start_line, std::mem::take(&mut cells)));
                } else {
                    cells.clear();
                }
                line += 1;
                start_line = line;
            }
            '\n' => {
                cell.push(ch);
                line += 1;
            }
            '\r' if !quoted => {}
            _ => cell.push(ch),
        }
    }
    if quoted {
        return Err(CoreError::invalid(format!("Aspas incompletas na linha {start_line}.")));
    }
    cells.push(cell.trim().into());
    if cells.iter().any(|cell| !cell.is_empty()) {
        records.push((start_line, cells));
    }
    if !(2..=20001).contains(&records.len()) {
        return Err(CoreError::invalid("Informe cabeçalho e entre 1 e 20000 elementos."));
    }
    let headers = &records[0].1;
    if headers.iter().any(|header| header.is_empty())
        || headers.iter().collect::<BTreeSet<_>>().len() != headers.len()
    {
        return Err(CoreError::invalid("Cabeçalhos vazios ou repetidos."));
    }
    Ok(records)
}
