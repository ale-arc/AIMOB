//! Shared storage for sealed professional records (framing reviews and decisions): same columns,
//! one table each.

use super::rows::SealedRecord;
use crate::{CoreError, Result};
use rusqlite::{Connection, OptionalExtension, params};
use uuid::Uuid;

#[derive(Clone, Copy)]
pub(super) enum SealedTable {
    FramingReviews,
    Decisions,
}

impl SealedTable {
    const fn insert_sql(self) -> &'static str {
        match self {
            Self::FramingReviews => {
                "INSERT INTO framing_reviews (
                    id, appraisal_id, execution_id, subject_id, document, document_hash, created_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)"
            }
            Self::Decisions => {
                "INSERT INTO decisions (
                    id, appraisal_id, execution_id, subject_id, document, document_hash, created_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)"
            }
        }
    }

    const fn select_by_id_sql(self) -> &'static str {
        match self {
            Self::FramingReviews => {
                "SELECT id, appraisal_id, execution_id, subject_id, document_hash, document, created_at
                 FROM framing_reviews WHERE id = ?1"
            }
            Self::Decisions => {
                "SELECT id, appraisal_id, execution_id, subject_id, document_hash, document, created_at
                 FROM decisions WHERE id = ?1"
            }
        }
    }

    pub(super) const fn list_sql(self) -> &'static str {
        match self {
            Self::FramingReviews => {
                "SELECT id, appraisal_id, execution_id, subject_id, document_hash, document, created_at
                 FROM framing_reviews
                 WHERE appraisal_id = ?1
                 ORDER BY created_at DESC, id DESC
                 LIMIT 100"
            }
            Self::Decisions => {
                "SELECT id, appraisal_id, execution_id, subject_id, document_hash, document, created_at
                 FROM decisions
                 WHERE appraisal_id = ?1
                 ORDER BY created_at DESC, id DESC
                 LIMIT 100"
            }
        }
    }

    const fn not_found_message(self) -> &'static str {
        match self {
            Self::FramingReviews => "Enquadramento profissional não encontrado.",
            Self::Decisions => "Decisão profissional não encontrada.",
        }
    }
}

pub(super) fn insert_sealed_record(
    conn: &Connection,
    table: SealedTable,
    record: SealedRecord,
) -> Result<()> {
    let doc_json = serde_json::to_string(&record.document)?;
    conn.execute(
        table.insert_sql(),
        params![
            record.id.to_string(),
            record.appraisal_id.to_string(),
            record.execution_id.to_string(),
            record.subject_id.to_string(),
            doc_json,
            record.hash,
            record.created_at,
        ],
    )?;
    Ok(())
}

pub(super) fn get_sealed_record<T>(
    conn: &Connection,
    table: SealedTable,
    id: Uuid,
    mapper: fn(&rusqlite::Row<'_>) -> rusqlite::Result<T>,
) -> Result<T> {
    conn.query_row(table.select_by_id_sql(), params![id.to_string()], mapper)
        .optional()?
        .ok_or_else(|| CoreError::not_found(table.not_found_message()))
}
