/// Stack reserved for the main thread, where Tauri dispatches every command. In release builds the
/// command future, which holds a whole `Document`, is moved there by value and overflows the 1 MiB
/// that MSVC reserves by default (#175). `tests/stack_reserve.rs` checks the executable.
const MAIN_THREAD_STACK_BYTES: u32 = 8 * 1024 * 1024;

fn main() {
    // Since tauri-build 2.8 the Windows resource (Common Controls v6 manifest included) is linked
    // into every target, test binaries too, so integration tests need no manifest of their own.
    // The update channel is compiled in from the release environment (`src/updates.rs`).
    println!("cargo:rerun-if-env-changed=AIMOB_UPDATER_PUBKEY");
    println!("cargo:rerun-if-env-changed=AIMOB_UPDATER_ENDPOINT");
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg-bins=/STACK:{MAIN_THREAD_STACK_BYTES}");
    }
    tauri_build::build();
}
