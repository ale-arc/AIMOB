//! veraPDF adapter (#48): `verapdf --flavour <1b|2b> --format json` on an installed veraPDF,
//! run with the Java found on this machine. Nothing is bundled or downloaded.
//!
//! The verdict needs both witnesses to agree: exit code 0 with a compliant JSON report is
//! `conforme`, exit code 1 with a non-compliant one is `reprovado`; anything else (another code,
//! an unreadable report, the time limit) is an error, never a verdict.

use super::{
    PdfaFlavour, PdfaValidator, PdfaVerdict, VALIDATION_TIMEOUT, ValidatorInfo, ValidatorKind,
    libreoffice::UNKNOWN_VERSION,
    process::{CommandSpec, Outcome, ProcessRunner, SystemRunner},
};
use crate::{CoreError, Result};
use std::{
    path::{Path, PathBuf},
    time::Duration,
};

const LABEL: &str = "veraPDF";
const VERSION_PROBE_TIMEOUT: Duration = Duration::from_secs(30);
const REGISTRY_PROBE_TIMEOUT: Duration = Duration::from_secs(15);
/// A failing report lists up to 100 failed checks per rule; far below this cap.
const REPORT_CAPTURE_LIMIT: u64 = 32 * 1024 * 1024;
const MAX_REPORTED_ERROR_CHARS: usize = 400;
const PDF_FILENAME: &str = "laudo.pdf";
/// Registry keys where the Java installers record `CurrentVersion` and, under it, `JavaHome`.
const JAVA_REGISTRY_KEYS: [&str; 3] = [
    r"HKLM\SOFTWARE\JavaSoft\JDK",
    r"HKLM\SOFTWARE\JavaSoft\JRE",
    r"HKLM\SOFTWARE\JavaSoft\Java Runtime Environment",
];

/// An installed veraPDF, with the Java it runs on.
pub struct VeraPdf<R = SystemRunner> {
    program: PathBuf,
    java: PathBuf,
    version: String,
    runner: R,
}

impl VeraPdf<SystemRunner> {
    /// Looks for Java (`JAVA_HOME`, `PATH`, registry) and then for veraPDF (install folders,
    /// `PATH`). Either missing means no validator: the PDF/A stays "não validado".
    pub fn detect() -> Option<Self> {
        let java = find_java(&SystemRunner, &java_candidates(), reg_exe().as_deref())?;
        Self::locate(SystemRunner, &candidates(), java)
    }
}

impl<R: ProcessRunner> VeraPdf<R> {
    /// Takes the first existing candidate and reads its version.
    pub(crate) fn locate(runner: R, candidates: &[PathBuf], java: PathBuf) -> Option<Self> {
        let program = candidates.iter().find(|path| path.is_file())?.clone();
        let mut found = Self { program, java, version: UNKNOWN_VERSION.into(), runner };
        found.version = found.read_version();
        Some(found)
    }

    /// The launcher script finds Java through these variables, so the Java found by detection
    /// (even one known only to the registry) is the one that runs.
    fn command(&self, timeout: Duration) -> CommandSpec {
        let spec = CommandSpec::new(&self.program, timeout).env("JAVACMD", &self.java);
        match self.java.parent().and_then(Path::parent) {
            Some(home) => spec.env("JAVA_HOME", home),
            None => spec,
        }
    }

    fn read_version(&self) -> String {
        match self.runner.run(&self.command(VERSION_PROBE_TIMEOUT).arg("--version")) {
            Ok(Outcome::Exited { success: true, stdout, .. }) => {
                probe_version(&stdout).unwrap_or_else(|| UNKNOWN_VERSION.into())
            }
            _ => UNKNOWN_VERSION.into(),
        }
    }
}

impl<R: ProcessRunner> PdfaValidator for VeraPdf<R> {
    fn info(&self) -> ValidatorInfo {
        ValidatorInfo::new(ValidatorKind::VeraPdf, &self.version)
    }

    fn validate(&self, pdf: &[u8], flavour: PdfaFlavour) -> Result<PdfaVerdict> {
        let dir = tempfile::Builder::new().prefix("aimob-pdfa-").tempdir()?;
        let source = dir.path().join(PDF_FILENAME);
        std::fs::write(&source, pdf)?;
        let spec = self
            .command(VALIDATION_TIMEOUT)
            .args(["--flavour", flavour.as_str(), "--format", "json"])
            .arg(&source)
            .capture_up_to(REPORT_CAPTURE_LIMIT);
        verdict(self.runner.run(&spec)?)
    }
}

/// Reads the verdict from the exit code and the JSON report, which must agree.
fn verdict(outcome: Outcome) -> Result<PdfaVerdict> {
    let (code, stdout, stderr) = match outcome {
        Outcome::TimedOut => {
            return Err(CoreError::storage(format!(
                "O {LABEL} não concluiu a validação em {} s e foi encerrado.",
                VALIDATION_TIMEOUT.as_secs()
            )));
        }
        Outcome::Exited { code, stdout, stderr, .. } => (code, stdout, stderr),
    };
    let report = stdout.find('{').map(|start| stdout[start..].trim_end()).unwrap_or_default();
    let compliant = report_compliance(report);
    match (code, compliant) {
        (Some(0), Some(true)) => Ok(PdfaVerdict { compliant: true, report: report.into() }),
        (Some(1), Some(false)) => Ok(PdfaVerdict { compliant: false, report: report.into() }),
        _ => {
            let detail = if stderr.trim().is_empty() { &stdout } else { &stderr };
            let detail: String = detail.trim().chars().take(MAX_REPORTED_ERROR_CHARS).collect();
            let code = code.map_or_else(|| "sem código".to_string(), |c| format!("código {c}"));
            Err(CoreError::storage(format!(
                "O {LABEL} não chegou a um resultado de validação ({code}){}",
                if detail.is_empty() { String::new() } else { format!(": {detail}") }
            )))
        }
    }
}

/// `Some(true)` when every validation result in the report is compliant, `Some(false)` when
/// one is not, `None` when the report is not JSON or carries no result. The verdict keys are
/// booleans named `compliant` (JSON report) or `isCompliant` (as in the XML report); counts in
/// the batch summary share the name but are numbers, and are ignored.
fn report_compliance(report: &str) -> Option<bool> {
    fn collect(value: &serde_json::Value, found: &mut Vec<bool>) {
        match value {
            serde_json::Value::Object(map) => {
                for (key, value) in map {
                    match (key.as_str(), value) {
                        ("compliant" | "isCompliant", serde_json::Value::Bool(b)) => found.push(*b),
                        _ => collect(value, found),
                    }
                }
            }
            serde_json::Value::Array(items) => items.iter().for_each(|v| collect(v, found)),
            _ => {}
        }
    }
    let value: serde_json::Value = serde_json::from_str(report).ok()?;
    let mut found = Vec::new();
    collect(&value, &mut found);
    (!found.is_empty()).then(|| found.iter().all(|b| *b))
}

/// `veraPDF 1.26.2` (or a line naming it) → `1.26.2`.
fn probe_version(stdout: &str) -> Option<String> {
    stdout
        .split_whitespace()
        .map(|token| token.trim_start_matches(['v', 'V']))
        .find(|token| token.starts_with(|c: char| c.is_ascii_digit()) && token.contains('.'))
        .map(str::to_string)
}

/// Java first from `JAVA_HOME`, then `PATH`, then the registry; the file must exist.
fn find_java(
    runner: &impl ProcessRunner,
    candidates: &[PathBuf],
    reg: Option<&Path>,
) -> Option<PathBuf> {
    if let Some(java) = candidates.iter().find(|path| path.is_file()) {
        return Some(java.clone());
    }
    let reg = reg?;
    JAVA_REGISTRY_KEYS.iter().find_map(|key| {
        let current = registry_value(runner, reg, key, "CurrentVersion")?;
        let home = registry_value(runner, reg, &format!(r"{key}\{current}"), "JavaHome")?;
        Some(PathBuf::from(home).join("bin").join(java_name())).filter(|java| java.is_file())
    })
}

/// `reg query <key> /v <name>` → the `REG_SZ` value.
fn registry_value(
    runner: &impl ProcessRunner,
    reg: &Path,
    key: &str,
    name: &str,
) -> Option<String> {
    let probe = CommandSpec::new(reg, REGISTRY_PROBE_TIMEOUT).args(["query", key, "/v", name]);
    let Ok(Outcome::Exited { success: true, stdout, .. }) = runner.run(&probe) else {
        return None;
    };
    stdout
        .lines()
        .find_map(|line| line.split_once("REG_SZ").map(|(_, value)| value.trim().to_string()))
        .filter(|value| !value.is_empty())
}

fn java_name() -> &'static str {
    if cfg!(windows) { "java.exe" } else { "java" }
}

fn reg_exe() -> Option<PathBuf> {
    if !cfg!(windows) {
        return None;
    }
    Some(PathBuf::from(std::env::var_os("SystemRoot")?).join("System32").join("reg.exe"))
}

fn java_candidates() -> Vec<PathBuf> {
    let mut found = Vec::new();
    if let Some(home) = std::env::var_os("JAVA_HOME") {
        found.push(PathBuf::from(home).join("bin").join(java_name()));
    }
    if let Some(path) = std::env::var_os("PATH") {
        found.extend(std::env::split_paths(&path).map(|dir| dir.join(java_name())));
    }
    found
}

/// Install folders first known, then `PATH`; the launcher may sit at the root or in `bin`.
fn candidates() -> Vec<PathBuf> {
    let launcher = if cfg!(windows) { "verapdf.bat" } else { "verapdf" };
    let mut roots = Vec::new();
    if cfg!(windows) {
        for var in ["ProgramFiles", "ProgramFiles(x86)", "ProgramW6432", "LOCALAPPDATA"] {
            if let Some(root) = std::env::var_os(var) {
                roots.push(PathBuf::from(root).join("veraPDF"));
            }
        }
        if let Some(home) = std::env::var_os("USERPROFILE") {
            roots.push(PathBuf::from(home).join("veraPDF"));
        }
    } else {
        if let Some(home) = std::env::var_os("HOME") {
            roots.push(PathBuf::from(home).join("verapdf"));
        }
        roots.push(PathBuf::from("/opt/verapdf"));
    }
    let mut found: Vec<PathBuf> = roots
        .iter()
        .flat_map(|root| [root.join(launcher), root.join("bin").join(launcher)])
        .collect();
    if let Some(path) = std::env::var_os("PATH") {
        found.extend(std::env::split_paths(&path).map(|dir| dir.join(launcher)));
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::report_pdf::process::tests::{FakeRunner, exited, failed};

    const PDF: &[u8] = b"%PDF-1.7\nconteudo\n%%EOF\n";

    fn report(compliant: bool) -> String {
        format!(
            r#"{{"report":{{"jobs":[{{"itemDetails":{{"name":"laudo.pdf"}},"validationResult":[{{"profileName":"PDF/A-2B validation profile","compliant":{compliant}}}]}}],"batchSummary":{{"validationSummary":{{"compliant":{c},"nonCompliant":{n}}}}}}}}}"#,
            c = u8::from(compliant),
            n = u8::from(!compliant),
        )
    }

    fn validator(runner: FakeRunner) -> VeraPdf<FakeRunner> {
        VeraPdf {
            program: "C:/veraPDF/verapdf.bat".into(),
            java: PathBuf::from("C:/Java/jdk-21/bin/java.exe"),
            version: "1.26.2".into(),
            runner,
        }
    }

    fn env<'a>(spec: &'a CommandSpec, key: &str) -> Option<&'a std::ffi::OsStr> {
        spec.envs.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_os_str())
    }

    #[test]
    fn a_compliant_report_with_exit_code_zero_is_conforming() {
        let runner = FakeRunner::default().then(|spec| {
            let pdf = PathBuf::from(spec.args.last().expect("pdf"));
            assert_eq!(std::fs::read(&pdf).expect("pdf written"), PDF);
            Ok(exited(true, &report(true)))
        });

        let verdict = validator(runner.clone()).validate(PDF, PdfaFlavour::Pdfa2b).expect("ok");

        assert!(verdict.compliant);
        assert_eq!(verdict.report, report(true).into_bytes());
        let spec = runner.call(0);
        let args: Vec<String> =
            spec.args.iter().map(|a| a.to_string_lossy().into_owned()).collect();
        assert_eq!(&args[..4], ["--flavour", "2b", "--format", "json"]);
        assert_eq!(spec.timeout, VALIDATION_TIMEOUT);
        assert_eq!(env(&spec, "JAVACMD"), Some("C:/Java/jdk-21/bin/java.exe".as_ref()));
        assert_eq!(env(&spec, "JAVA_HOME"), Some("C:/Java/jdk-21".as_ref()));
        assert!(!PathBuf::from(&args[4]).exists(), "temporary directory must be removed");
    }

    #[test]
    fn exit_code_one_with_a_failing_report_is_rejected_with_the_report() {
        let runner = FakeRunner::default().then(|_| Ok(failed(1, &report(false), "")));

        let verdict = validator(runner.clone()).validate(PDF, PdfaFlavour::Pdfa1b).expect("ok");

        assert!(!verdict.compliant);
        assert_eq!(verdict.report, report(false).into_bytes());
        assert_eq!(runner.call(0).args[1], "1b");
    }

    #[test]
    fn disagreeing_or_unreadable_results_are_errors_not_verdicts() {
        for outcome in [
            exited(true, &report(false)),
            failed(1, &report(true), ""),
            failed(7, "", "Couldn't parse file"),
            exited(true, "não é JSON"),
            exited(true, r#"{"report":{"jobs":[]}}"#),
        ] {
            let runner = FakeRunner::default().then(move |_| Ok(outcome));
            let err = validator(runner).validate(PDF, PdfaFlavour::Pdfa2b).expect_err("error");
            assert!(
                matches!(&err, CoreError::Storage(msg) if msg.contains("não chegou a um resultado")),
                "{err}"
            );
        }
    }

    #[test]
    fn the_time_limit_ends_the_validation() {
        let runner = FakeRunner::default().then(|_| Ok(Outcome::TimedOut));
        let err = validator(runner.clone()).validate(PDF, PdfaFlavour::Pdfa2b).expect_err("late");
        assert!(matches!(&err, CoreError::Storage(msg) if msg.contains("foi encerrado")), "{err}");
        assert_eq!(runner.call(0).timeout, VALIDATION_TIMEOUT);
    }

    #[test]
    fn log_lines_before_the_report_are_left_out_of_the_evidence() {
        let stdout = format!("INFO: iniciando\n{}\n", report(true));
        let runner = FakeRunner::default().then(move |_| Ok(exited(true, &stdout)));
        let verdict = validator(runner).validate(PDF, PdfaFlavour::Pdfa2b).expect("ok");
        assert_eq!(verdict.report, report(true).into_bytes());
    }

    #[test]
    fn report_compliance_reads_arrays_objects_and_the_xml_style_key() {
        assert_eq!(report_compliance(&report(true)), Some(true));
        assert_eq!(report_compliance(&report(false)), Some(false));
        assert_eq!(
            report_compliance(r#"{"report":{"jobs":[{"validationResult":{"compliant":true}}]}}"#),
            Some(true)
        );
        assert_eq!(
            report_compliance(r#"{"jobs":[{"validationReport":{"isCompliant":false}}]}"#),
            Some(false)
        );
        assert_eq!(report_compliance(r#"{"batchSummary":{"compliant":1}}"#), None);
    }

    #[test]
    fn locate_reads_the_version_with_the_found_java() {
        let dir = tempfile::tempdir().expect("dir");
        let program = dir.path().join("verapdf.bat");
        std::fs::write(&program, b"").expect("fake launcher");
        let runner = FakeRunner::default()
            .then(|_| Ok(exited(true, "veraPDF 1.26.2\nBuilt: 2024-05-01\n")))
            .then(|_| Ok(Outcome::TimedOut));
        let java = PathBuf::from("C:/Java/bin/java.exe");
        let missing = dir.path().join("ausente").join("verapdf.bat");

        let found = VeraPdf::locate(runner.clone(), &[missing, program.clone()], java.clone())
            .expect("found");

        assert_eq!(found.program, program);
        assert_eq!(found.info(), ValidatorInfo::new(ValidatorKind::VeraPdf, "1.26.2"));
        let probe = runner.call(0);
        assert_eq!(probe.args, vec![std::ffi::OsString::from("--version")]);
        assert_eq!(env(&probe, "JAVACMD"), Some(java.as_os_str()));

        let hung = VeraPdf::locate(runner, std::slice::from_ref(&program), java).expect("found");
        assert_eq!(hung.version, UNKNOWN_VERSION);
        assert!(
            VeraPdf::locate(FakeRunner::default(), &[dir.path().join("x.bat")], "j".into())
                .is_none()
        );
    }

    #[test]
    fn java_comes_from_candidates_then_the_registry() {
        let dir = tempfile::tempdir().expect("dir");
        let java_home = dir.path().join("jdk 21");
        let java = java_home.join("bin").join(java_name());
        std::fs::create_dir_all(java.parent().expect("bin")).expect("bin dir");
        std::fs::write(&java, b"").expect("fake java");

        let on_path = find_java(&FakeRunner::default(), std::slice::from_ref(&java), None);
        assert_eq!(on_path.as_ref(), Some(&java));

        let home = java_home.to_string_lossy().into_owned();
        let runner = FakeRunner::default()
            .then(|_| Ok(failed(1, "", "ERRO: chave não encontrada")))
            .then(|_| Ok(exited(true, "\r\n    CurrentVersion    REG_SZ    21\r\n")))
            .then(move |_| Ok(exited(true, &format!("    JavaHome    REG_SZ    {home}\r\n"))));
        let missing = dir.path().join("nada").join(java_name());

        let from_registry =
            find_java(&runner, std::slice::from_ref(&missing), Some(Path::new("reg.exe")));

        assert_eq!(from_registry, Some(java));
        let args: Vec<String> =
            runner.call(2).args.iter().map(|a| a.to_string_lossy().into_owned()).collect();
        assert_eq!(args, ["query", r"HKLM\SOFTWARE\JavaSoft\JRE\21", "/v", "JavaHome"]);

        assert_eq!(find_java(&FakeRunner::default(), &[missing], None), None);
    }

    #[test]
    fn without_java_in_the_registry_there_is_no_validator_java() {
        let runner = FakeRunner::default()
            .then(|_| Ok(failed(1, "", "")))
            .then(|_| Ok(failed(1, "", "")))
            .then(|_| Ok(failed(1, "", "")));
        assert_eq!(find_java(&runner, &[], Some(Path::new("reg.exe"))), None);
        assert_eq!(runner.calls.lock().expect("calls").len(), 3);
    }

    #[test]
    fn probe_version_takes_the_dotted_number() {
        assert_eq!(probe_version("veraPDF 1.26.2\n").as_deref(), Some("1.26.2"));
        assert_eq!(probe_version("veraPDF v1.28.1 (build)").as_deref(), Some("1.28.1"));
        assert_eq!(probe_version("sem versão"), None);
    }

    /// Real veraPDF on a PDF that is not PDF/A; run with
    /// `cargo test -p aimob-core -- --ignored verapdf_rejects`.
    #[test]
    #[ignore = "exige o veraPDF (com Java) instalado; avisa e sai quando não houver"]
    fn verapdf_rejects_a_plain_pdf() {
        let Some(validator) = VeraPdf::detect() else {
            eprintln!("AVISO: veraPDF ou Java não encontrado; validação real não testada.");
            return;
        };
        let plain = b"%PDF-1.4\n1 0 obj<</Type/Catalog/Pages 2 0 R>>endobj\n2 0 obj<</Type/Pages/Kids[]/Count 0>>endobj\ntrailer<</Root 1 0 R>>\n%%EOF\n";
        let verdict = validator.validate(plain, PdfaFlavour::Pdfa2b).expect("verdict");
        assert!(!verdict.compliant);
    }
}
