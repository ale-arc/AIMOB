//! Queries for individual factor sample acts (F4): one receipt, its acts and the appraisal
//! revision they produce are written in the same transaction.

use super::appraisals::revise;
use crate::{
    CoreError, Result,
    factor_sample_judgments::{Commit, Fact},
    sealed_read::RawAppraisal,
};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use uuid::Uuid;

pub(super) fn commit(conn: &mut Connection, commit: &Commit<'_>) -> Result<RawAppraisal> {
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let appraisal = revise(
        &tx,
        commit.appraisal_id,
        commit.expected_revision,
        commit.document_wire,
        commit.document_hash,
        commit.justification,
        commit.recorded_at,
    )?;
    let receipt = &commit.receipt;
    tx.execute(
        "INSERT INTO factor_sample_receipts
             (id, appraisal_id, subject_id, idempotency_key, command_hash, document,
              document_hash, recorded_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            receipt.id.to_string(),
            commit.appraisal_id.to_string(),
            commit.subject_id,
            commit.idempotency_key,
            commit.command_hash,
            serde_json::to_string(&receipt.document)?,
            receipt.hash,
            commit.recorded_at
        ],
    )?;
    for (order, act) in commit.acts.iter().enumerate() {
        tx.execute(
            "INSERT INTO factor_sample_acts
                 (id, appraisal_id, receipt_id, act_order, element_id, action, document,
                  document_hash, recorded_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                act.id.to_string(),
                commit.appraisal_id.to_string(),
                receipt.id.to_string(),
                i64::try_from(order + 1)
                    .map_err(|_| CoreError::invalid("Ordem do ato fora do limite."))?,
                act.document["elementId"].as_str(),
                act.document["action"].as_str(),
                serde_json::to_string(&act.document)?,
                act.hash,
                commit.recorded_at
            ],
        )?;
    }
    tx.commit()?;
    Ok(appraisal)
}

pub(super) fn receipt_by_key(
    conn: &Connection,
    appraisal_id: Uuid,
    idempotency_key: &str,
) -> Result<Option<(Uuid, String)>> {
    conn.query_row(
        "SELECT id, command_hash FROM factor_sample_receipts
         WHERE appraisal_id = ?1 AND idempotency_key = ?2",
        params![appraisal_id.to_string(), idempotency_key],
        |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
    )
    .optional()?
    .map(|(id, hash)| Ok((parse(&id)?, hash)))
    .transpose()
}

fn table(receipt: bool) -> &'static str {
    if receipt { "factor_sample_receipts" } else { "factor_sample_acts" }
}

pub(super) fn fact(
    conn: &Connection,
    appraisal_id: Uuid,
    id: Uuid,
    receipt: bool,
) -> Result<Option<Fact>> {
    let sql = format!(
        "SELECT id, document, document_hash FROM {} WHERE appraisal_id = ?1 AND id = ?2",
        table(receipt)
    );
    conn.query_row(&sql, params![appraisal_id.to_string(), id.to_string()], row_to_fact)
        .optional()?
        .transpose()
}

pub(super) fn facts(conn: &Connection, appraisal_id: Uuid, receipt: bool) -> Result<Vec<Fact>> {
    let order = if receipt { "recorded_at, id" } else { "recorded_at, receipt_id, act_order" };
    let sql = format!(
        "SELECT id, document, document_hash FROM {} WHERE appraisal_id = ?1 ORDER BY {order}",
        table(receipt)
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(params![appraisal_id.to_string()], row_to_fact)?;
    rows.map(|row| row?).collect()
}

type FactRow = Result<Fact>;

fn row_to_fact(row: &rusqlite::Row<'_>) -> rusqlite::Result<FactRow> {
    let id: String = row.get(0)?;
    let document: String = row.get(1)?;
    let hash: String = row.get(2)?;
    Ok((|| Ok(Fact { id: parse(&id)?, hash, document: serde_json::from_str(&document)? }))())
}

fn parse(id: &str) -> Result<Uuid> {
    Uuid::parse_str(id).map_err(|_| CoreError::integrity("Identificador de ato local inválido."))
}
