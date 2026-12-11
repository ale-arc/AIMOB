//! "Sobre" area: application, engine and database schema versions of this binary.

use crate::{diagnostics::traced, error::DesktopResult};
use aimob_core::version::AppInfo;

/// About operations underlying the thin `#[tauri::command]` boundary.
pub mod ops {
    use super::*;

    /// Versions compiled into the running application.
    pub fn app_info() -> AppInfo {
        AppInfo::current()
    }
}

#[tauri::command]
pub async fn get_app_info() -> DesktopResult<AppInfo> {
    traced("get_app_info", None, async { Ok(ops::app_info()) }).await
}
