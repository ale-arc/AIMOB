//! Single product version (#744): what the "Sobre" area, the backup and the diagnostic report.
//!
//! The source is `[workspace.package] version` in the root `Cargo.toml`, inherited by every crate
//! and by the Tauri bundle (`tauri.conf.json` omits `version`). The `package.json` files mirror it
//! and `bun run version:check` keeps them aligned.

use crate::{service::ENGINE_VERSION, sqlite::SCHEMA_VERSION};
use serde::{Deserialize, Serialize};

/// AIMOB application version (SemVer), shared by the shell, core and engine crates.
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Versions of this binary: application, calculation engine and local database schema.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppInfo {
    pub app_version: String,
    pub engine_version: String,
    pub schema_version: i64,
}

impl AppInfo {
    /// Versions compiled into the running binary.
    pub fn current() -> Self {
        Self {
            app_version: APP_VERSION.to_string(),
            engine_version: ENGINE_VERSION.to_string(),
            schema_version: SCHEMA_VERSION,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_and_engine_share_the_workspace_version() {
        let info = AppInfo::current();
        assert_eq!(info.app_version, env!("CARGO_PKG_VERSION"));
        assert_eq!(info.engine_version, format!("aimob-engine:{}", info.app_version));
        assert_eq!(info.schema_version, SCHEMA_VERSION);
    }

    #[test]
    fn app_version_is_plain_semver() {
        let core = APP_VERSION.split('-').next().expect("core");
        let parts: Vec<_> = core.split('.').collect();
        assert_eq!(parts.len(), 3, "{APP_VERSION}");
        assert!(parts.iter().all(|part| part.parse::<u64>().is_ok()), "{APP_VERSION}");
    }

    #[test]
    fn serializes_in_camel_case_for_the_ipc() {
        let value = serde_json::to_value(AppInfo::current()).expect("json");
        assert!(value.get("appVersion").is_some());
        assert!(value.get("engineVersion").is_some());
        assert!(value.get("schemaVersion").is_some());
    }
}
