//! Os testes de integração do crate num binário só. Cada arquivo de `tests/` virava um binário
//! próprio, e cada um ligava o crate e todas as dependências de novo: era a maior parte do tempo e da
//! CPU do `rust:test`. O nextest continua rodando cada teste num processo próprio. Um arquivo novo
//! entra como `mod` aqui; o teste no fim reprova se faltar algum.

mod backup_integration;
mod blob_sweep_background;
mod blob_sweep_measurement;
mod conclusion_docx_integration;
mod core_sqlite_integration;
mod cost_composition_integration;
mod cost_depreciation_integration;
mod cost_evolutive_integration;
mod executions_integration;
mod factor_case;
mod factor_conclusion_integration;
mod factor_documentary_framing_integration;
mod factor_documents_integration;
mod factor_framing_integration;
mod factor_homogenization_integration;
mod factor_mean_interval_integration;
mod factor_sample_judgments_integration;
mod factor_sanitation_preview_integration;
mod factor_sources_integration;
mod factor_value_conversion_integration;
mod income_capitalization_integration;
mod income_dcf_integration;
mod income_scenarios_integration;
mod income_schedule_integration;
mod inference_scope_integration;
mod involutive_integration;
mod model_behavior_integration;
mod model_search_cancellation_integration;
mod model_search_configuration_integration;
mod model_search_table_integration;
mod port_conformance;
mod profile_rules_integration;
mod reference_model_integration;
mod retransformation_integration;
mod review_regime_integration;
mod sample_import_mapping_integration;
mod sanitation_integration;
mod sealed_read_integration;
mod search_selection_integration;
mod sqlite_lock_timing_integration;
mod structured_inspection_integration;
mod support_integration;
mod variable_registry_integration;

/// Com `autotests = false`, um arquivo de `tests/` fora da lista acima não compila nem roda, e
/// ninguém percebe. Este teste reprova enquanto houver um.
#[test]
fn every_test_file_is_a_module_of_this_binary() {
    let declared = include_str!("integration.rs");
    let tests = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let mut missing: Vec<String> = std::fs::read_dir(tests)
        .expect("a pasta tests/ existe")
        .filter_map(|entry| {
            let path = entry.expect("entrada legível").path();
            let stem = path.file_stem()?.to_str()?.to_owned();
            (path.extension()? == "rs" && stem != "integration").then_some(stem)
        })
        .filter(|stem| !declared.contains(&format!("\nmod {stem};")))
        .collect();
    missing.sort();
    assert!(missing.is_empty(), "declare em tests/integration.rs: {missing:?}");
}
