//! Calculation execution commands: running methods, listing executions and response curves.

use super::{parse_method, parse_uuid, validate_revision};
use crate::{
    diagnostics::traced, error::DesktopResult, searches::ProgressThrottle, state::DesktopState,
};
use aimob_core::{
    Execution, SealedListItem, model_search::SearchProgress, models::ExecutionMethod,
};
use std::ops::ControlFlow;
use tauri::{State, ipc::Channel};

/// Execution operations underlying the thin `#[tauri::command]` boundary.
pub mod ops {
    use super::*;

    /// Compiles and executes regression, model-search, or factors off the UI thread via `spawn_blocking`.
    pub async fn run_method(
        state: &DesktopState,
        appraisal_id: &str,
        method: &str,
        expected_revision: i32,
    ) -> DesktopResult<Execution> {
        let method = parse_method(method)?;
        if method == ExecutionMethod::ModelSearch {
            return run_model_search(state, appraisal_id, expected_revision, |_| {}).await;
        }
        let id = parse_uuid(appraisal_id, "avaliação")?;
        let revision = validate_revision(expected_revision)?;
        state.run_blocking(move |service| service.run_method(id, method, revision)).await
    }

    /// Runs the model search, at most one per appraisal, reporting throttled progress to
    /// `on_progress`. Stopped by `cancel_execution`, it fails with `cancelled` and writes nothing.
    pub async fn run_model_search(
        state: &DesktopState,
        appraisal_id: &str,
        expected_revision: i32,
        on_progress: impl Fn(SearchProgress) + Send + 'static,
    ) -> DesktopResult<Execution> {
        let id = parse_uuid(appraisal_id, "avaliação")?;
        let revision = validate_revision(expected_revision)?;
        let ticket = state.searches().begin(id)?;
        state
            .run_blocking(move |service| {
                let throttle = ProgressThrottle::default();
                service.run_model_search(id, revision, &|progress| {
                    if throttle.admit(progress) {
                        on_progress(progress);
                    }
                    if ticket.cancelled() {
                        ControlFlow::Break(())
                    } else {
                        ControlFlow::Continue(())
                    }
                })
            })
            .await
    }

    /// Asks the appraisal's running model search to stop;  when none is running.
    pub fn cancel_execution(state: &DesktopState, appraisal_id: &str) -> DesktopResult<bool> {
        let id = parse_uuid(appraisal_id, "avaliação")?;
        Ok(state.searches().cancel(id))
    }

    /// Explicitly starts the limited homogenization over the case's canonical factor preparation.
    pub async fn run_factor_homogenization(
        state: &DesktopState,
        appraisal_id: &str,
        expected_revision: i32,
    ) -> DesktopResult<Execution> {
        let id = parse_uuid(appraisal_id, "avaliação")?;
        let revision = validate_revision(expected_revision)?;
        state.run_blocking(move |service| service.run_factor_homogenization(id, revision)).await
    }

    /// Explicitly starts the read-only Chauvenet preview under the named contract and criterion.
    pub async fn run_factor_sanitation_preview(
        state: &DesktopState,
        appraisal_id: &str,
        expected_revision: i32,
        selection: aimob_core::factor_sanitation_preview::Selection,
    ) -> DesktopResult<Execution> {
        let id = parse_uuid(appraisal_id, "avaliação")?;
        let revision = validate_revision(expected_revision)?;
        state
            .run_blocking(move |service| {
                service.run_factor_sanitation_preview(id, revision, selection)
            })
            .await
    }

    /// Explicitly starts the IC80 candidate under the named contract and family; never adoptable.
    pub async fn run_factor_mean_interval(
        state: &DesktopState,
        appraisal_id: &str,
        expected_revision: i32,
        selection: aimob_core::factor_mean_interval::Selection,
    ) -> DesktopResult<Execution> {
        let id = parse_uuid(appraisal_id, "avaliação")?;
        let revision = validate_revision(expected_revision)?;
        state
            .run_blocking(move |service| service.run_factor_mean_interval(id, revision, selection))
            .await
    }

    /// Lists calculation executions for an appraisal, each one verified or an integrity incident.
    pub async fn list_executions(
        state: &DesktopState,
        appraisal_id: &str,
    ) -> DesktopResult<Vec<SealedListItem<Execution>>> {
        let id = parse_uuid(appraisal_id, "avaliação")?;
        state.run_blocking(move |service| service.list_executions(id)).await
    }

    /// Reads the documentary plan of a sealed IC80 execution; nothing is stored.
    pub async fn factor_documentary_framing(
        state: &DesktopState,
        execution_id: &str,
    ) -> DesktopResult<serde_json::Value> {
        let execution = parse_uuid(execution_id, "execução")?;
        state.run_blocking(move |service| service.factor_documentary_framing(execution)).await
    }

    /// Reads the candidate magnitudes of a sealed IC80 execution; nothing is stored.
    pub async fn factor_value_conversion(
        state: &DesktopState,
        execution_id: &str,
    ) -> DesktopResult<serde_json::Value> {
        let execution = parse_uuid(execution_id, "execução")?;
        state.run_blocking(move |service| service.factor_value_conversion(execution)).await
    }

    /// Computes the on-demand response curve of a sealed regression for one subject and variable.
    pub async fn response_curve(
        state: &DesktopState,
        execution_id: &str,
        subject_id: &str,
        variable: &str,
    ) -> DesktopResult<serde_json::Value> {
        let execution = parse_uuid(execution_id, "execução")?;
        let subject = parse_uuid(subject_id, "avaliando")?;
        let key = variable.to_string();
        state.run_blocking(move |service| service.response_curve(execution, subject, &key)).await
    }
}

#[tauri::command]
pub async fn run_method(
    state: State<'_, DesktopState>,
    appraisal_id: String,
    method: String,
    expected_revision: i32,
) -> DesktopResult<Execution> {
    traced("run_method", Some(&appraisal_id), async {
        ops::run_method(&state, &appraisal_id, &method, expected_revision).await
    })
    .await
}

#[tauri::command]
pub async fn run_model_search(
    state: State<'_, DesktopState>,
    appraisal_id: String,
    expected_revision: i32,
    on_progress: Channel<SearchProgress>,
) -> DesktopResult<Execution> {
    traced("run_model_search", Some(&appraisal_id), async {
        ops::run_model_search(&state, &appraisal_id, expected_revision, move |progress| {
            // A closed window only loses the progress; the search itself goes on.
            let _ = on_progress.send(progress);
        })
        .await
    })
    .await
}

#[tauri::command]
pub async fn cancel_execution(
    state: State<'_, DesktopState>,
    appraisal_id: String,
) -> DesktopResult<bool> {
    traced("cancel_execution", Some(&appraisal_id), async {
        ops::cancel_execution(&state, &appraisal_id)
    })
    .await
}

#[tauri::command]
pub async fn run_factor_homogenization(
    state: State<'_, DesktopState>,
    appraisal_id: String,
    expected_revision: i32,
) -> DesktopResult<Execution> {
    traced("run_factor_homogenization", Some(&appraisal_id), async {
        ops::run_factor_homogenization(&state, &appraisal_id, expected_revision).await
    })
    .await
}

#[tauri::command]
pub async fn run_factor_sanitation_preview(
    state: State<'_, DesktopState>,
    appraisal_id: String,
    expected_revision: i32,
    selection: aimob_core::factor_sanitation_preview::Selection,
) -> DesktopResult<Execution> {
    traced("run_factor_sanitation_preview", Some(&appraisal_id), async {
        ops::run_factor_sanitation_preview(&state, &appraisal_id, expected_revision, selection)
            .await
    })
    .await
}

#[tauri::command]
pub async fn run_factor_mean_interval(
    state: State<'_, DesktopState>,
    appraisal_id: String,
    expected_revision: i32,
    selection: aimob_core::factor_mean_interval::Selection,
) -> DesktopResult<Execution> {
    traced("run_factor_mean_interval", Some(&appraisal_id), async {
        ops::run_factor_mean_interval(&state, &appraisal_id, expected_revision, selection).await
    })
    .await
}

#[tauri::command]
pub async fn list_executions(
    state: State<'_, DesktopState>,
    appraisal_id: String,
) -> DesktopResult<Vec<SealedListItem<Execution>>> {
    traced("list_executions", Some(&appraisal_id), async {
        ops::list_executions(&state, &appraisal_id).await
    })
    .await
}

#[tauri::command]
pub async fn factor_documentary_framing(
    state: State<'_, DesktopState>,
    execution_id: String,
) -> DesktopResult<serde_json::Value> {
    traced("factor_documentary_framing", None, async {
        ops::factor_documentary_framing(&state, &execution_id).await
    })
    .await
}

#[tauri::command]
pub async fn factor_value_conversion(
    state: State<'_, DesktopState>,
    execution_id: String,
) -> DesktopResult<serde_json::Value> {
    traced("factor_value_conversion", None, async {
        ops::factor_value_conversion(&state, &execution_id).await
    })
    .await
}

#[tauri::command]
pub async fn response_curve(
    state: State<'_, DesktopState>,
    execution_id: String,
    subject_id: String,
    variable: String,
) -> DesktopResult<serde_json::Value> {
    traced("response_curve", None, async {
        ops::response_curve(&state, &execution_id, &subject_id, &variable).await
    })
    .await
}
