//! Professional framing review commands.

use super::parse_uuid;
use crate::{diagnostics::traced, error::DesktopResult, state::DesktopState};
use aimob_core::{FramingReview, FramingReviewInput, SealedListItem};
use tauri::State;

/// Framing review operations underlying the thin `#[tauri::command]` boundary.
pub mod ops {
    use super::*;

    /// Lists professional framing reviews for an appraisal after verifying their SHA-256 seals.
    pub async fn list_framing_reviews(
        state: &DesktopState,
        appraisal_id: &str,
    ) -> DesktopResult<Vec<SealedListItem<FramingReview>>> {
        let id = parse_uuid(appraisal_id, "avaliação")?;
        state.run_blocking(move |service| service.list_framing_reviews(id)).await
    }

    /// Records an immutable professional framing judgment bound to a frozen regression
    /// execution or factor IC80.
    pub async fn record_framing_review(
        state: &DesktopState,
        appraisal_id: &str,
        input: FramingReviewInput,
    ) -> DesktopResult<FramingReview> {
        let id = parse_uuid(appraisal_id, "avaliação")?;
        state.run_blocking(move |service| service.record_framing_review(id, input)).await
    }
}

#[tauri::command]
pub async fn list_framing_reviews(
    state: State<'_, DesktopState>,
    appraisal_id: String,
) -> DesktopResult<Vec<SealedListItem<FramingReview>>> {
    traced("list_framing_reviews", Some(&appraisal_id), async {
        ops::list_framing_reviews(&state, &appraisal_id).await
    })
    .await
}

#[tauri::command]
pub async fn record_framing_review(
    state: State<'_, DesktopState>,
    appraisal_id: String,
    input: FramingReviewInput,
) -> DesktopResult<FramingReview> {
    traced("record_framing_review", Some(&appraisal_id), async {
        ops::record_framing_review(&state, &appraisal_id, input).await
    })
    .await
}
