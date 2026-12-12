use crate::state::{DesktopState, logs_dir_in};
use tauri::{Manager, webview::PageLoadEvent};

pub mod commands;
pub mod diagnostics;
pub mod e2e;
pub mod error;
pub mod files;
pub mod periodic_backup;
pub mod preferences;
pub mod searches;
pub mod state;
pub mod updates;

/// Builds the Tauri v2 desktop application with native dialog/opener/updater plugins and local
/// SQLite state. The updater's IPC commands are not granted to the webview: updates go through
/// `commands::updates`, which asks for confirmation and takes a backup first.
pub fn build_app() -> tauri::Builder<tauri::Wry> {
    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(updates::PendingUpdate::default());
    let builder = match e2e::plugin() {
        Some(error_capture) => builder.plugin(error_capture),
        None => builder,
    };
    builder
        .setup(|app| {
            let data_dir = match e2e::data_dir()? {
                Some(isolated) => isolated,
                None => app.path().app_data_dir()?,
            };
            diagnostics::init(&logs_dir_in(&data_dir));
            let state = DesktopState::open_in_dir(&data_dir).inspect_err(|error| {
                tracing::error!(
                    error_code = error.code.as_str(),
                    "falha ao abrir os dados locais do aplicativo"
                );
            })?;
            app.manage(state);
            Ok(())
        })
        // `setup` runs before the page loads, and the opening sweep waits for it (#110). Tauri
        // creates the window before `setup`, but delivers this event from the event loop, on the
        // same thread and after `setup` returns: the state is already managed here.
        .on_page_load(|webview, payload| {
            if let Some(state) = webview.try_state::<DesktopState>() {
                on_window_page_load(&state, payload.event());
            }
        })
        .invoke_handler(invoke_handler())
}

/// Asks for the opening's orphan sweep and periodic backup once the window's page has finished
/// loading, so the window shows before any disk work starts; reloads of the page do not repeat
/// them (#29, #72, #110). Both run in the background.
pub fn on_window_page_load(state: &DesktopState, event: PageLoadEvent) {
    if matches!(event, PageLoadEvent::Finished) {
        state.sweep_orphans_after_opening();
        let state = state.clone();
        tauri::async_runtime::spawn(async move { periodic_backup::run_at_opening(&state).await });
    }
}

/// Every IPC command the client can call. Generic over the runtime so the wire contract test
/// (`tests/ipc_wire_contract.rs`) replays its input fixtures through this same handler on the mock
/// runtime; that test also reads this list from the source as the set of commands to cover.
pub fn invoke_handler<R: tauri::Runtime>()
-> impl Fn(tauri::ipc::Invoke<R>) -> bool + Send + Sync + 'static {
    tauri::generate_handler![
        commands::about::get_app_info,
        commands::profile::get_local_profile,
        commands::profile::save_local_profile,
        commands::appraisals::list_appraisals,
        commands::appraisals::get_appraisal,
        commands::appraisals::create_appraisal,
        commands::appraisals::update_appraisal,
        commands::appraisals::appraisal_deletion_impact,
        commands::appraisals::delete_appraisal,
        commands::appraisals::list_appraisal_history,
        commands::appraisals::income_schedule,
        commands::appraisals::income_capitalization,
        commands::appraisals::income_dcf,
        commands::appraisals::involutive,
        commands::income_scenarios::income_scenarios,
        commands::income_scenarios::export_income_scenarios_docx,
        commands::cost::cost_reproduction,
        commands::cost::cost_reedition,
        commands::cost::preview_cost_source_import,
        commands::cost_evolutive::cost_evolutive,
        commands::cost_evolutive::list_land_decisions,
        commands::cost_evolutive::export_cost_evolutive_docx,
        commands::cost_evolutive::export_cost_reedition_docx,
        commands::sample::preview_sample_import,
        commands::sample::confirm_sample_import,
        commands::sample::read_workbook,
        commands::sample::find_import_mapping,
        commands::sample::delete_import_mapping,
        commands::factor_sources::list_factor_sources,
        commands::factor_sources::create_factor_source,
        commands::factor_sources::add_factor_source_version,
        commands::factor_sources::withdraw_factor_source,
        commands::evidence::upload_evidence,
        commands::evidence::open_evidence,
        commands::executions::run_method,
        commands::executions::run_model_search,
        commands::executions::cancel_execution,
        commands::executions::run_factor_homogenization,
        commands::executions::run_factor_sanitation_preview,
        commands::executions::run_factor_mean_interval,
        commands::factor_judgments::factor_professional_declaration,
        commands::factor_judgments::confirm_factor_sample_judgments,
        commands::factor_judgments::list_factor_sample_acts,
        commands::executions::list_executions,
        commands::executions::response_curve,
        commands::executions::factor_documentary_framing,
        commands::executions::factor_value_conversion,
        commands::factor_documents::generate_factor_document,
        commands::factor_documents::list_factor_documents,
        commands::factor_documents::factor_document_readiness,
        commands::factor_documents::export_factor_document_docx,
        commands::factor_documents::factor_adoption_domain,
        commands::framing::list_framing_reviews,
        commands::framing::record_framing_review,
        commands::decisions::list_decisions,
        commands::decisions::adoption_basis,
        commands::decisions::conclusion_state,
        commands::decisions::record_decision,
        commands::reports::list_reports,
        commands::reports::report_readiness,
        commands::reports::generate_report_docx,
        commands::reports::export_report_docx,
        commands::reports::open_report_docx,
        commands::report_pdfs::report_pdf_converters,
        commands::report_pdfs::generate_report_pdf,
        commands::report_pdfs::list_report_pdfs,
        commands::report_pdfs::open_report_pdf,
        commands::backup::export_backup,
        commands::backup::inspect_backup,
        commands::backup::restore_backup,
        commands::periodic_backup::get_periodic_backup,
        commands::periodic_backup::save_periodic_backup_preferences,
        commands::periodic_backup::pick_periodic_backup_folder,
        commands::diagnostics::export_diagnostic,
        commands::updates::check_for_update,
        commands::updates::install_update,
        commands::updates::get_update_preferences,
        commands::updates::save_update_preferences,
    ]
}

/// Starts the Tauri v2 desktop event loop.
pub fn run() {
    diagnostics::install_panic_hook();
    build_app()
        .run(tauri::generate_context!())
        .expect("Falha ao inicializar o aplicativo desktop AIMOB");
}
