fn main() {
    // Since tauri-build 2.8 the Windows resource (Common Controls v6 manifest included) is linked
    // into every target, test binaries too, so integration tests need no manifest of their own.
    // The update channel is compiled in from the release environment (`src/updates.rs`).
    println!("cargo:rerun-if-env-changed=AIMOB_UPDATER_PUBKEY");
    println!("cargo:rerun-if-env-changed=AIMOB_UPDATER_ENDPOINT");
    tauri_build::build();
}
