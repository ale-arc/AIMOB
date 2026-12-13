//! Os testes de integração do crate num binário só. Cada arquivo de `tests/` virava um binário
//! próprio, e cada um ligava o crate e todas as dependências de novo: era a maior parte do tempo e da
//! CPU do `rust:test`. O nextest continua rodando cada teste num processo próprio. Um arquivo novo
//! entra como `mod` aqui; o teste no fim reprova se faltar algum.

mod assurance_manifest;
mod boundary_tie_contract;
mod complementary_diagnostics;
mod complementary_diagnostics_contract;
mod cost_composition_contract;
mod cost_depreciation_contract;
mod cost_evolutive_contract;
mod factor_documentary_framing_contract;
mod factor_foundation_contract;
mod factor_homogenization_protocol;
mod factor_mean_interval_contract;
mod factor_mean_interval_qualification;
mod factor_preparation_contract;
mod factor_sample_judgments_contract;
mod factor_sanitation_preview_contract;
mod factor_value_conversion_contract;
mod factors_contract;
mod financial_contract;
mod financial_decimal_contract;
mod income_capitalization_contract;
mod income_dcf_contract;
mod income_involutive_contract;
mod income_scenarios_contract;
mod income_schedule_contract;
mod inference_scope_contract;
mod least_squares_contract;
mod lognormal_interval_contract;
mod method_interface;
mod model_behavior;
mod model_search_configuration_contract;
mod model_search_contract;
mod model_search_observer_contract;
mod model_search_table_contract;
mod multivariate_support;
mod numeric_saturation_contract;
mod pdf_text;
mod policy_seal;
mod professional_review_contract;
mod profile_rules;
mod rebuild_correctness;
mod regression_contract;
mod regression_framing;
mod report_generation_contract;
mod retransformation_contract;
mod retransformation_history;
mod retransformation_smearing;
mod robust_joint_contract;
mod sha256_hex;
mod transform_catalog_contract;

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
