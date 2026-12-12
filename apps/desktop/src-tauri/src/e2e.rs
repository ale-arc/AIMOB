//! Ganchos do teste de fumaça ponta a ponta, ativos só no build com `--features e2e`.
//!
//! O WebDriver não alcança o diálogo nativo de arquivo nem deve tocar o diretório de dados real
//! do usuário. No build de teste, o diretório de dados e o dos diálogos vêm de variáveis de
//! ambiente obrigatórias, e um script de inicialização registra os erros da WebView (console,
//! exceções, rejeições e violações de CSP) para o roteiro conferir. Fora desse build, cada função
//! devolve o comportamento normal e nenhum gancho entra no executável.

use crate::error::DesktopResult;
use std::path::PathBuf;
use tauri::{Runtime, plugin::TauriPlugin};

/// Diretório de dados isolado do teste; substitui `%APPDATA%` do aplicativo.
pub const DATA_DIR_ENV: &str = "AIMOB_E2E_DATA_DIR";
/// Diretório onde os diálogos nativos de salvar e abrir são respondidos sem janela.
pub const DIALOG_DIR_ENV: &str = "AIMOB_E2E_DIALOG_DIR";

/// Diretório de dados injetado; `None` fora do build de teste.
pub fn data_dir() -> DesktopResult<Option<PathBuf>> {
    enabled::data_dir()
}

/// Destino que o diálogo de salvar devolveria: `<dir>/<nome sugerido>`; `None` fora do build de teste.
pub fn save_path(file_name: &str) -> DesktopResult<Option<PathBuf>> {
    enabled::save_path(file_name)
}

/// Arquivo que o diálogo de abrir devolveria: o único do diretório com uma das extensões.
pub fn open_path(extensions: &[&str]) -> DesktopResult<Option<PathBuf>> {
    enabled::open_path(extensions)
}

/// Pasta que o diálogo de pasta devolveria: o próprio diretório dos diálogos; `None` fora do build
/// de teste.
pub fn folder() -> DesktopResult<Option<PathBuf>> {
    enabled::folder()
}

/// Plugin que instala a captura de erros da WebView; `None` fora do build de teste.
pub fn plugin<R: Runtime>() -> Option<TauriPlugin<R>> {
    enabled::plugin()
}

#[cfg(feature = "e2e")]
mod enabled {
    use super::{DATA_DIR_ENV, DIALOG_DIR_ENV};
    use crate::error::DesktopResult;
    use std::path::PathBuf;
    use tauri::{Runtime, plugin::TauriPlugin};

    pub fn data_dir() -> DesktopResult<Option<PathBuf>> {
        super::required_dir(DATA_DIR_ENV).map(Some)
    }

    pub fn save_path(file_name: &str) -> DesktopResult<Option<PathBuf>> {
        Ok(Some(super::required_dir(DIALOG_DIR_ENV)?.join(file_name)))
    }

    pub fn open_path(extensions: &[&str]) -> DesktopResult<Option<PathBuf>> {
        super::unique_file_with_extension(&super::required_dir(DIALOG_DIR_ENV)?, extensions)
            .map(Some)
    }

    pub fn folder() -> DesktopResult<Option<PathBuf>> {
        super::required_dir(DIALOG_DIR_ENV).map(Some)
    }

    pub fn plugin<R: Runtime>() -> Option<TauriPlugin<R>> {
        Some(
            tauri::plugin::Builder::new("e2e")
                .js_init_script(include_str!("e2e-error-capture.js"))
                .build(),
        )
    }
}

#[cfg(not(feature = "e2e"))]
mod enabled {
    use crate::error::DesktopResult;
    use std::path::PathBuf;
    use tauri::{Runtime, plugin::TauriPlugin};

    pub fn data_dir() -> DesktopResult<Option<PathBuf>> {
        Ok(None)
    }

    pub fn save_path(_file_name: &str) -> DesktopResult<Option<PathBuf>> {
        Ok(None)
    }

    pub fn open_path(_extensions: &[&str]) -> DesktopResult<Option<PathBuf>> {
        Ok(None)
    }

    pub fn folder() -> DesktopResult<Option<PathBuf>> {
        Ok(None)
    }

    pub fn plugin<R: Runtime>() -> Option<TauriPlugin<R>> {
        None
    }
}

/// Lê um diretório absoluto obrigatório: no build de teste, a ausência é erro, nunca o padrão.
#[cfg(any(feature = "e2e", test))]
fn required_dir(name: &str) -> DesktopResult<PathBuf> {
    use crate::error::DesktopError;
    let dir = std::env::var_os(name).map(PathBuf::from).filter(|dir| dir.is_absolute());
    dir.ok_or_else(|| {
        DesktopError::invalid(format!(
            "Build de teste ponta a ponta: defina {name} com um diretório absoluto."
        ))
    })
}

#[cfg(any(feature = "e2e", test))]
fn unique_file_with_extension(
    dir: &std::path::Path,
    extensions: &[&str],
) -> DesktopResult<PathBuf> {
    use crate::error::DesktopError;
    let matches_extension = |path: &PathBuf| {
        path.extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| extensions.iter().any(|wanted| ext.eq_ignore_ascii_case(wanted)))
    };
    let mut found: Vec<PathBuf> = std::fs::read_dir(dir)?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.is_file() && matches_extension(path))
        .collect();
    match found.len() {
        1 => Ok(found.remove(0)),
        count => Err(DesktopError::invalid(format!(
            "Build de teste ponta a ponta: esperado um arquivo {} em {}, encontrados {count}.",
            extensions.join("/"),
            dir.display()
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::ErrorCode;
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn hooks_are_inert_outside_the_e2e_build() {
        if cfg!(feature = "e2e") {
            return;
        }
        assert!(data_dir().expect("sem gancho").is_none());
        assert!(save_path("laudo.docx").expect("sem gancho").is_none());
        assert!(open_path(&["zip"]).expect("sem gancho").is_none());
        assert!(folder().expect("sem gancho").is_none());
    }

    #[test]
    fn required_dir_rejects_missing_and_relative_paths() {
        let missing = required_dir("AIMOB_E2E_VARIAVEL_QUE_NAO_EXISTE").expect_err("ausente");
        assert_eq!(missing.code, ErrorCode::Invalid);
        assert!(missing.message.contains("AIMOB_E2E_VARIAVEL_QUE_NAO_EXISTE"));
    }

    #[test]
    fn open_path_picks_the_single_file_with_the_extension() {
        let dir = tempdir().expect("tempdir");
        let none = unique_file_with_extension(dir.path(), &["zip"]).expect_err("nenhum");
        assert!(none.message.contains("encontrados 0"));

        fs::write(dir.path().join("laudo.docx"), b"docx").expect("docx");
        let backup = dir.path().join("backup.ZIP");
        fs::write(&backup, b"zip").expect("zip");
        assert_eq!(unique_file_with_extension(dir.path(), &["zip"]).expect("único"), backup);

        fs::write(dir.path().join("outro.zip"), b"zip").expect("outro");
        let ambiguous = unique_file_with_extension(dir.path(), &["zip"]).expect_err("ambíguo");
        assert!(ambiguous.message.contains("encontrados 2"));
    }
}
