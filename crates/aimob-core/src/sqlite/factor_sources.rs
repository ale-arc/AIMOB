//! Queries for versioned factor sources (F1): append-only versions and withdrawals.

use crate::{
    CoreError, Result,
    factor_sources::{SourceRecord, Withdrawal},
    sealed_read::RawFactorSource,
};
use aimob_engine::factors::source_contract::SourceVersion;
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use uuid::Uuid;

pub(super) fn insert_factor_source(conn: &mut Connection, record: &SourceRecord) -> Result<()> {
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let scope = serde_json::to_value(&record.scope)?;
    tx.execute(
        "INSERT INTO factor_sources (id, scope, appraisal_id, created_at) VALUES (?1, ?2, ?3, ?4)",
        params![
            record.id.to_string(),
            scope.as_str().unwrap_or_default(),
            record.appraisal_id.map(|id| id.to_string()),
            record.created_at
        ],
    )?;
    for version in &record.versions {
        insert_source_version(&tx, version)?;
    }
    tx.commit()?;
    Ok(())
}

pub(super) fn append_factor_source_version(
    conn: &mut Connection,
    version: &SourceVersion,
) -> Result<()> {
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let source = version.source_id.as_str();
    let withdrawn: bool = tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM factor_source_withdrawals WHERE source_id = ?1)",
        params![source],
        |row| row.get(0),
    )?;
    if withdrawn {
        return Err(CoreError::invalid(
            "Fonte retirada de novo uso conserva somente seu histórico.",
        ));
    }
    let latest: Option<u32> = tx.query_row(
        "SELECT MAX(version) FROM factor_source_versions WHERE source_id = ?1",
        params![source],
        |row| row.get(0),
    )?;
    if latest.map(|value| value + 1) != Some(version.version) {
        return Err(CoreError::conflict(
            "A fonte mudou desde a versão lida; revise a versão atual antes de publicar.",
        ));
    }
    insert_source_version(&tx, version)?;
    tx.commit()?;
    Ok(())
}

pub(super) fn append_factor_source_withdrawal(
    conn: &mut Connection,
    act: &Withdrawal,
) -> Result<()> {
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let withdrawn: bool = tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM factor_source_withdrawals WHERE source_id = ?1)",
        params![act.source_id.to_string()],
        |row| row.get(0),
    )?;
    if withdrawn {
        return Err(CoreError::conflict("Fonte já retirada; o ato anterior permanece íntegro."));
    }
    tx.execute(
        "INSERT INTO factor_source_withdrawals (id, source_id, act, act_hash, recorded_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
            act.id.to_string(),
            act.source_id.to_string(),
            serde_json::to_string(act)?,
            act.hash,
            act.recorded_at
        ],
    )?;
    tx.commit()?;
    Ok(())
}

pub(super) fn factor_source(conn: &Connection, id: Uuid) -> Result<Option<RawFactorSource>> {
    let row: Option<(String, String, Option<String>, String)> = conn
        .query_row(
            "SELECT id, scope, appraisal_id, created_at FROM factor_sources WHERE id = ?1",
            params![id.to_string()],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .optional()?;
    row.map(|row| source_record(conn, row)).transpose()
}

pub(super) fn list_factor_sources(conn: &Connection) -> Result<Vec<RawFactorSource>> {
    let mut stmt = conn.prepare(
        "SELECT id, scope, appraisal_id, created_at FROM factor_sources ORDER BY created_at DESC, id DESC",
    )?;
    let rows = stmt
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)))?
        .collect::<std::result::Result<Vec<(String, String, Option<String>, String)>, _>>()?;
    rows.into_iter().map(|row| source_record(conn, row)).collect()
}

fn insert_source_version(conn: &Connection, version: &SourceVersion) -> Result<()> {
    conn.execute(
        "INSERT INTO factor_source_versions (source_id, version, publication, publication_hash)
         VALUES (?1, ?2, ?3, ?4)",
        params![version.source_id, version.version, serde_json::to_string(version)?, version.hash],
    )?;
    Ok(())
}

/// Each row of a source's items, parsed, with the seal of its column; nothing is checked here.
fn sealed_items<T: serde::de::DeserializeOwned>(
    conn: &Connection,
    sql: &str,
    id: &str,
) -> Result<Vec<(T, String)>> {
    let mut stmt = conn.prepare(sql)?;
    let rows = stmt
        .query_map(params![id], |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)))?;
    rows.map(|row| {
        let (body, seal) = row?;
        Ok((serde_json::from_str(&body)?, seal))
    })
    .collect()
}

fn source_record(
    conn: &Connection,
    (id, scope, appraisal_id, created_at): (String, String, Option<String>, String),
) -> Result<RawFactorSource> {
    let invalid = || CoreError::integrity("Registro de fonte de fatores corrompido.");
    let versions = sealed_items(
        conn,
        "SELECT publication, publication_hash FROM factor_source_versions WHERE source_id = ?1 ORDER BY version",
        &id,
    )?;
    let withdrawals = sealed_items(
        conn,
        "SELECT act, act_hash FROM factor_source_withdrawals WHERE source_id = ?1 ORDER BY recorded_at, id",
        &id,
    )?;
    let source = SourceRecord {
        id: Uuid::parse_str(&id).map_err(|_| invalid())?,
        scope: serde_json::from_value(serde_json::Value::String(scope))?,
        appraisal_id: appraisal_id
            .map(|value| Uuid::parse_str(&value).map_err(|_| invalid()))
            .transpose()?,
        created_at,
        versions: Vec::new(),
        withdrawals: Vec::new(),
    };
    Ok(RawFactorSource::new(source, versions, withdrawals))
}
