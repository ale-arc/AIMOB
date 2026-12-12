//! Os testes de integração do crate num binário só. Cada arquivo de `tests/` virava um binário
//! próprio, e cada um ligava o crate e todas as dependências de novo: era a maior parte do tempo e da
//! CPU do `rust:test`. O nextest continua rodando cada teste num processo próprio. Um arquivo novo
//! entra como `mod` aqui; o teste no fim reprova se faltar algum.

mod journey {
    pub mod evolutive;
    pub mod factors;
}
mod desktop_ipc_integration;
mod diagnostics_integration;
mod ipc_wire_contract;
mod periodic_backup_integration;
mod stack_reserve;
mod updates_integration;
mod wire;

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
