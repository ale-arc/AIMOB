//! Queries for sealed professional framing reviews.

use super::{
    appraisals::list_appraisal_rows,
    rows::{SealedRecord, row_to_framing_review},
    sealed::{SealedTable, get_sealed_record, insert_sealed_record},
};
use crate::{Result, models::FramingReview};
use rusqlite::Connection;
use uuid::Uuid;

pub(super) fn insert_framing_review(
    conn: &Connection,
    review: &FramingReview,
) -> Result<FramingReview> {
    insert_sealed_record(
        conn,
        SealedTable::FramingReviews,
        SealedRecord {
            id: review.id,
            appraisal_id: review.appraisal_id,
            execution_id: review.execution_id,
            subject_id: review.subject_id,
            hash: review.hash.clone(),
            document: review.document.clone(),
            created_at: review.created_at.clone(),
        },
    )?;
    Ok(review.clone())
}

pub(super) fn get_framing_review(conn: &Connection, id: Uuid) -> Result<FramingReview> {
    get_sealed_record(conn, SealedTable::FramingReviews, id, row_to_framing_review)
}

pub(super) fn list_framing_reviews(
    conn: &Connection,
    appraisal_id: Uuid,
) -> Result<Vec<FramingReview>> {
    list_appraisal_rows(
        conn,
        appraisal_id,
        SealedTable::FramingReviews.list_sql(),
        row_to_framing_review,
    )
}
