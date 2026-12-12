//! Preference files of this machine: small JSON files under the application data directory, outside
//! the database, so a restored backup never changes them.

use crate::error::{DesktopError, DesktopResult};
use serde::{Serialize, de::DeserializeOwned};
use std::{fs, path::Path};

/// Reads a preference; a missing, unreadable or invalid file yields the default and never blocks
/// opening.
pub fn load<T: DeserializeOwned + Default>(path: &Path, is_valid: impl Fn(&T) -> bool) -> T {
    let Ok(raw) = fs::read(path) else {
        return T::default();
    };
    serde_json::from_slice(&raw).ok().filter(is_valid).unwrap_or_else(|| {
        let file = path.file_name().unwrap_or_default().to_string_lossy();
        tracing::warn!(%file, "preferência ilegível; usando o padrão");
        T::default()
    })
}

/// Writes a preference through a temporary file renamed over the previous one.
pub fn save(path: &Path, preference: &impl Serialize) -> DesktopResult<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let temporary = path.with_extension("json.tmp");
    let rendered = serde_json::to_vec_pretty(preference)
        .map_err(|_| DesktopError::internal("Falha ao preparar a preferência para gravação."))?;
    fs::write(&temporary, rendered)?;
    fs::rename(&temporary, path)?;
    Ok(())
}
