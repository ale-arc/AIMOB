//! LibreOffice adapter: `soffice --headless --convert-to pdf` with a throwaway user profile.

use super::{
    CONVERSION_TIMEOUT, ConverterInfo, ConverterKind, PdfConverter, convert_in_scratch,
    process::{CommandSpec, Outcome, ProcessRunner, SystemRunner},
    require_success,
};
use crate::Result;
use std::{
    ffi::OsString,
    path::{Path, PathBuf},
    time::Duration,
};

const LABEL: &str = "LibreOffice";
const VERSION_PROBE_TIMEOUT: Duration = Duration::from_secs(20);
pub(super) const UNKNOWN_VERSION: &str = "desconhecida";

/// An installed LibreOffice found on this machine.
pub struct LibreOffice<R = SystemRunner> {
    program: PathBuf,
    version: String,
    runner: R,
}

impl LibreOffice<SystemRunner> {
    /// Looks for LibreOffice on `PATH` and in its usual installation folders.
    pub fn detect() -> Option<Self> {
        Self::locate(SystemRunner, &candidates())
    }
}

impl<R: ProcessRunner> LibreOffice<R> {
    /// Takes the first existing candidate and reads its version.
    pub(crate) fn locate(runner: R, candidates: &[PathBuf]) -> Option<Self> {
        let program = candidates.iter().find(|path| path.is_file())?.clone();
        let version = read_version(&runner, &program);
        Some(Self { program, version, runner })
    }
}

impl<R: ProcessRunner> PdfConverter for LibreOffice<R> {
    fn info(&self) -> ConverterInfo {
        ConverterInfo::new(ConverterKind::LibreOffice, &self.version)
    }

    fn convert(&self, docx: &[u8]) -> Result<Vec<u8>> {
        self.convert_to(docx, PLAIN_FILTER)
    }

    fn convert_pdfa(&self, docx: &[u8]) -> Result<Vec<u8>> {
        self.convert_to(docx, PDFA_2B_FILTER)
    }
}

/// Plain PDF export, as before #48.
const PLAIN_FILTER: &str = "pdf";
/// `writer_pdf_Export` with `SelectPdfVersion` 2, which is PDF/A-2b (LibreOffice PDF export
/// parameters).
const PDFA_2B_FILTER: &str =
    r#"pdf:writer_pdf_Export:{"SelectPdfVersion":{"type":"long","value":"2"}}"#;

impl<R: ProcessRunner> LibreOffice<R> {
    fn convert_to(&self, docx: &[u8], filter: &str) -> Result<Vec<u8>> {
        convert_in_scratch(docx, LABEL, |scratch| {
            // A profile of its own keeps the conversion apart from a LibreOffice already open.
            let profile = OsString::from(format!(
                "-env:UserInstallation={}",
                file_url(&scratch.dir.join("perfil"))
            ));
            let spec = CommandSpec::new(&self.program, CONVERSION_TIMEOUT)
                .arg(profile)
                .args(["--headless", "--norestore", "--nologo", "--nodefault", "--nolockcheck"])
                .args(["--convert-to", filter, "--outdir"])
                .arg(scratch.dir)
                .arg(scratch.source);
            require_success(self.runner.run(&spec)?, LABEL)
        })
    }
}

/// Install folders first known, then `PATH`; the first existing file wins.
fn candidates() -> Vec<PathBuf> {
    let mut found = Vec::new();
    if cfg!(windows) {
        for var in ["ProgramFiles", "ProgramFiles(x86)", "ProgramW6432"] {
            if let Some(root) = std::env::var_os(var) {
                found.push(
                    PathBuf::from(root).join("LibreOffice").join("program").join("soffice.exe"),
                );
            }
        }
    } else if cfg!(target_os = "macos") {
        found.push(PathBuf::from("/Applications/LibreOffice.app/Contents/MacOS/soffice"));
    }
    let names: &[&str] = if cfg!(windows) { &["soffice.exe"] } else { &["soffice", "libreoffice"] };
    if let Some(path) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path) {
            found.extend(names.iter().map(|name| dir.join(name)));
        }
    }
    found
}

/// `program/version.ini` on Windows (where `soffice.exe --version` prints nothing), else
/// `soffice --version`.
fn read_version(runner: &impl ProcessRunner, program: &Path) -> String {
    if let Some(version) = program
        .parent()
        .and_then(|dir| std::fs::read_to_string(dir.join("version.ini")).ok())
        .and_then(|ini| ini_version(&ini))
    {
        return version;
    }
    match runner.run(&CommandSpec::new(program, VERSION_PROBE_TIMEOUT).arg("--version")) {
        Ok(Outcome::Exited { success: true, stdout, .. }) => {
            probe_version(&stdout).unwrap_or_else(|| UNKNOWN_VERSION.into())
        }
        _ => UNKNOWN_VERSION.into(),
    }
}

fn ini_version(ini: &str) -> Option<String> {
    ini.lines()
        .find_map(|line| line.trim().strip_prefix("MsiProductVersion="))
        .map(|version| version.trim().to_string())
        .filter(|version| !version.is_empty())
}

/// `LibreOffice 7.6.4.1 e19e193f88cd6c0525a17fb7a176ed8e6a3e2aa1` → `7.6.4.1`.
fn probe_version(stdout: &str) -> Option<String> {
    stdout
        .split_whitespace()
        .find(|token| token.starts_with(|c: char| c.is_ascii_digit()) && token.contains('.'))
        .map(str::to_string)
}

/// `file://` URL of a local path, percent-encoding all but unreserved characters.
fn file_url(path: &Path) -> String {
    let raw = path.to_string_lossy().replace('\\', "/");
    let mut url = String::from(if raw.starts_with('/') { "file://" } else { "file:///" });
    for byte in raw.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' | b'/' | b':' => {
                url.push(char::from(byte));
            }
            _ => url.push_str(&format!("%{byte:02X}")),
        }
    }
    url
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        CoreError,
        report_pdf::process::tests::{FakeRunner, exited, failed},
    };

    const PDF: &[u8] = b"%PDF-1.7\nconteudo\n%%EOF\n";

    fn installed(dir: &Path) -> PathBuf {
        let program = dir.join("soffice.exe");
        std::fs::write(&program, b"").expect("fake program");
        program
    }

    fn converter(runner: FakeRunner, program: PathBuf) -> LibreOffice<FakeRunner> {
        LibreOffice { program, version: "7.6.4.1".into(), runner }
    }

    #[test]
    fn locate_skips_missing_candidates_and_reads_version_ini() {
        let dir = tempfile::tempdir().expect("dir");
        let program = installed(dir.path());
        std::fs::write(
            dir.path().join("version.ini"),
            "[Version]\r\nMsiProductVersion=24.2.7.2\r\n",
        )
        .expect("ini");
        let missing = dir.path().join("ausente").join("soffice.exe");

        let found =
            LibreOffice::locate(FakeRunner::default(), &[missing, program.clone()]).expect("found");

        assert_eq!(found.program, program);
        assert_eq!(found.info(), ConverterInfo::new(ConverterKind::LibreOffice, "24.2.7.2"));
        assert!(found.runner.calls.lock().expect("calls").is_empty());
    }

    #[test]
    fn locate_probes_the_version_without_version_ini() {
        let dir = tempfile::tempdir().expect("dir");
        let program = installed(dir.path());
        let runner = FakeRunner::default()
            .then(|_| {
                Ok(exited(true, "LibreOffice 7.6.4.1 e19e193f88cd6c0525a17fb7a176ed8e6a3e2aa1\n"))
            })
            .then(|_| Ok(Outcome::TimedOut));

        let found =
            LibreOffice::locate(runner.clone(), std::slice::from_ref(&program)).expect("found");
        assert_eq!(found.version, "7.6.4.1");
        assert_eq!(runner.call(0).args, vec![OsString::from("--version")]);

        let hung = LibreOffice::locate(runner, &[program]).expect("found");
        assert_eq!(hung.version, UNKNOWN_VERSION);
    }

    #[test]
    fn locate_finds_nothing_when_no_candidate_exists() {
        let dir = tempfile::tempdir().expect("dir");
        assert!(
            LibreOffice::locate(FakeRunner::default(), &[dir.path().join("soffice.exe")]).is_none()
        );
    }

    #[test]
    fn convert_runs_headless_with_a_private_profile_and_cleans_up() {
        let runner = FakeRunner::default().then(|spec| {
            let source = PathBuf::from(spec.args.last().expect("source"));
            assert_eq!(std::fs::read(&source).expect("docx written"), b"DOCX");
            std::fs::write(source.with_extension("pdf"), PDF).expect("pdf");
            Ok(exited(true, ""))
        });
        let program = PathBuf::from("C:/LibreOffice/program/soffice.exe");

        let pdf = converter(runner.clone(), program.clone()).convert(b"DOCX").expect("converted");

        assert_eq!(pdf, PDF);
        let spec = runner.call(0);
        assert_eq!(spec.program, program);
        assert_eq!(spec.timeout, CONVERSION_TIMEOUT);
        let args: Vec<String> =
            spec.args.iter().map(|a| a.to_string_lossy().into_owned()).collect();
        assert!(args[0].starts_with("-env:UserInstallation=file://"), "{args:?}");
        assert!(args.windows(2).any(|pair| pair == ["--convert-to", "pdf"]));
        assert!(args.contains(&"--headless".to_string()));
        let scratch = PathBuf::from(&args[args.len() - 2]);
        assert!(!scratch.exists(), "temporary directory must be removed");
    }

    #[test]
    fn convert_pdfa_exports_pdfa_2b_through_the_pdf_filter() {
        let runner = FakeRunner::default().then(|spec| {
            let source = PathBuf::from(spec.args.last().expect("source"));
            std::fs::write(source.with_extension("pdf"), PDF).expect("pdf");
            Ok(exited(true, ""))
        });

        let pdf = converter(runner.clone(), "soffice".into()).convert_pdfa(b"DOCX").expect("pdfa");

        assert_eq!(pdf, PDF);
        let args: Vec<String> =
            runner.call(0).args.iter().map(|a| a.to_string_lossy().into_owned()).collect();
        let filter = args.iter().position(|a| a == "--convert-to").map(|i| &args[i + 1]);
        assert_eq!(
            filter.map(String::as_str),
            Some(r#"pdf:writer_pdf_Export:{"SelectPdfVersion":{"type":"long","value":"2"}}"#)
        );
        assert_eq!(
            ConverterKind::LibreOffice.pdfa_flavour(),
            crate::report_pdf::PdfaFlavour::Pdfa2b
        );
    }

    #[test]
    fn convert_reports_failure_timeout_and_missing_output() {
        let failing = FakeRunner::default()
            .then(|_| Ok(failed(1, "", "Error: source file could not be loaded")));
        let err = converter(failing, "soffice".into()).convert(b"DOCX").expect_err("failed");
        assert!(
            matches!(&err, CoreError::Storage(msg) if msg.contains("could not be loaded")),
            "{err}"
        );

        let hung = FakeRunner::default().then(|_| Ok(Outcome::TimedOut));
        let err = converter(hung, "soffice".into()).convert(b"DOCX").expect_err("timeout");
        assert!(matches!(&err, CoreError::Storage(msg) if msg.contains("foi encerrado")), "{err}");

        let silent = FakeRunner::default().then(|_| Ok(exited(true, "")));
        let err = converter(silent, "soffice".into()).convert(b"DOCX").expect_err("no output");
        assert!(
            matches!(&err, CoreError::Storage(msg) if msg.contains("sem gerar o PDF")),
            "{err}"
        );

        let garbage = FakeRunner::default().then(|spec| {
            let source = PathBuf::from(spec.args.last().expect("source"));
            std::fs::write(source.with_extension("pdf"), b"nao e pdf").expect("garbage");
            Ok(exited(true, ""))
        });
        let err = converter(garbage, "soffice".into()).convert(b"DOCX").expect_err("invalid");
        assert!(matches!(&err, CoreError::Storage(msg) if msg.contains("PDF válido")), "{err}");
    }

    #[test]
    fn file_url_encodes_spaces_and_non_ascii() {
        assert_eq!(
            file_url(Path::new(r"C:\Users\José Silva\perfil")),
            "file:///C:/Users/Jos%C3%A9%20Silva/perfil"
        );
        assert_eq!(file_url(Path::new("/tmp/a b")), "file:///tmp/a%20b");
    }

    /// Real conversion; run with `cargo test -p aimob-core -- --ignored libreoffice_converts`.
    #[test]
    #[ignore = "exige o LibreOffice instalado; avisa e sai quando não houver"]
    fn libreoffice_converts_a_real_docx() {
        let Some(converter) = LibreOffice::detect() else {
            eprintln!("AVISO: LibreOffice não encontrado; conversão real não testada.");
            return;
        };
        let pdf = converter.convert(&crate::report_pdf::tests::sample_docx()).expect("converted");
        crate::report_pdf::validate_pdf(&pdf).expect("valid pdf");
    }

    /// Real PDF/A-2b checked by a real veraPDF; run with
    /// `cargo test -p aimob-core -- --ignored libreoffice_pdfa_2b`.
    #[test]
    #[ignore = "exige o LibreOffice e o veraPDF (com Java) instalados; avisa e sai sem eles"]
    fn libreoffice_pdfa_2b_is_conforming_for_verapdf() {
        use crate::report_pdf::{PdfaFlavour, PdfaValidator, VeraPdf};
        let Some(converter) = LibreOffice::detect() else {
            eprintln!("AVISO: LibreOffice não encontrado; PDF/A-2b real não testado.");
            return;
        };
        let Some(validator) = VeraPdf::detect() else {
            eprintln!("AVISO: veraPDF ou Java não encontrado; validação real não testada.");
            return;
        };
        let pdf = converter.convert_pdfa(&crate::report_pdf::tests::sample_docx()).expect("pdfa");
        let verdict = validator.validate(&pdf, PdfaFlavour::Pdfa2b).expect("verdict");
        assert!(verdict.compliant, "{}", String::from_utf8_lossy(&verdict.report));
    }
}
