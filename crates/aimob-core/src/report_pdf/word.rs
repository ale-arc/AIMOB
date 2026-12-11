//! Microsoft Word adapter (Windows): COM automation through Windows PowerShell.
//!
//! Paths reach the script only through environment variables, never spliced into its text. The
//! script starts its own Word instance, writes that instance's process id for the time limit to
//! end it, and closes only what it opened: a Word the evaluator already had open is left alone.

use super::{
    CONVERSION_TIMEOUT, ConverterInfo, ConverterKind, PdfConverter, convert_in_scratch,
    process::{CommandSpec, Outcome, ProcessRunner, SystemRunner},
    require_success,
};
use crate::Result;
use std::{path::PathBuf, time::Duration};

const LABEL: &str = "Microsoft Word";
const REGISTRY_PROBE_TIMEOUT: Duration = Duration::from_secs(15);
const PID_FILENAME: &str = "word.pid";
const SOURCE_ENV: &str = "AIMOB_PDF_SOURCE";
const TARGET_ENV: &str = "AIMOB_PDF_TARGET";
const PID_ENV: &str = "AIMOB_PDF_PIDFILE";
/// `1` asks for PDF/A-1b (`UseISO19005_1`), the only PDF/A part Word exports.
const PDFA_ENV: &str = "AIMOB_PDF_PDFA";

/// `wdExportFormatPDF` = 17; `wdDoNotSaveChanges` = 0. Errors go to stderr as plain text (not
/// PowerShell's CLIXML) and Word is released on every path out.
const SCRIPT: &str = r#"
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$word = $null
$isOwn = $false
$failed = $false
try {
    $before = @(Get-Process -Name WINWORD -ErrorAction SilentlyContinue | ForEach-Object { $_.Id })
    $word = New-Object -ComObject Word.Application
    $own = @(Get-Process -Name WINWORD -ErrorAction SilentlyContinue | Where-Object { $before -notcontains $_.Id })
    $isOwn = $own.Count -eq 1
    if ($isOwn) {
        [System.IO.File]::WriteAllText($env:AIMOB_PDF_PIDFILE, [string]$own[0].Id)
        $word.Visible = $false
        $word.DisplayAlerts = 0
    }
    $doc = $word.Documents.Open($env:AIMOB_PDF_SOURCE, $false, $true, $false)
    try {
        if ($env:AIMOB_PDF_PDFA -eq '1') {
            # Positional: OpenAfterExport, OptimizeFor (print), Range (all), From, To, Item
            # (content), IncludeDocProps, KeepIRM, CreateBookmarks (none), DocStructureTags,
            # BitmapMissingFonts, UseISO19005_1 (PDF/A-1b).
            $doc.ExportAsFixedFormat($env:AIMOB_PDF_TARGET, 17, $false, 0, 0, 1, 1, 0, $true, $true, 0, $true, $true, $true)
        } else {
            $doc.ExportAsFixedFormat($env:AIMOB_PDF_TARGET, 17)
        }
    } finally {
        $doc.Close([ref]0)
    }
} catch {
    $failed = $true
    [Console]::Error.WriteLine($_.Exception.Message)
} finally {
    if ($null -ne $word) {
        try {
            if ($isOwn) { $word.Quit([ref]0) }
        } catch {
            $failed = $true
            [Console]::Error.WriteLine($_.Exception.Message)
        }
        [void][System.Runtime.InteropServices.Marshal]::ReleaseComObject($word)
    }
}
if ($failed) { exit 1 }
"#;

/// An installed Microsoft Word registered for COM automation.
pub struct Word<R = SystemRunner> {
    powershell: PathBuf,
    version: String,
    runner: R,
}

impl Word<SystemRunner> {
    /// Reads Word's COM registration; only Windows has one.
    pub fn detect() -> Option<Self> {
        if !cfg!(windows) {
            return None;
        }
        let system = PathBuf::from(std::env::var_os("SystemRoot")?).join("System32");
        Self::locate(
            SystemRunner,
            system.join("reg.exe"),
            system.join("WindowsPowerShell").join("v1.0").join("powershell.exe"),
        )
    }
}

impl<R: ProcessRunner> Word<R> {
    pub(crate) fn locate(runner: R, reg: PathBuf, powershell: PathBuf) -> Option<Self> {
        if !powershell.is_file() {
            return None;
        }
        let probe = CommandSpec::new(reg, REGISTRY_PROBE_TIMEOUT).args([
            "query",
            r"HKCR\Word.Application\CurVer",
            "/ve",
        ]);
        let Ok(Outcome::Exited { success: true, stdout, .. }) = runner.run(&probe) else {
            return None;
        };
        let version = registered_version(&stdout)?;
        Some(Self { powershell, version, runner })
    }
}

impl<R: ProcessRunner> PdfConverter for Word<R> {
    fn info(&self) -> ConverterInfo {
        ConverterInfo::new(ConverterKind::Word, &self.version)
    }

    fn convert(&self, docx: &[u8]) -> Result<Vec<u8>> {
        self.export(docx, false)
    }

    fn convert_pdfa(&self, docx: &[u8]) -> Result<Vec<u8>> {
        self.export(docx, true)
    }
}

impl<R: ProcessRunner> Word<R> {
    fn export(&self, docx: &[u8], pdfa: bool) -> Result<Vec<u8>> {
        convert_in_scratch(docx, LABEL, |scratch| {
            let pid_file = scratch.dir.join(PID_FILENAME);
            let spec = CommandSpec::new(&self.powershell, CONVERSION_TIMEOUT)
                .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass"])
                .arg("-EncodedCommand")
                .arg(encode_command(SCRIPT))
                .env(SOURCE_ENV, scratch.source)
                .env(TARGET_ENV, scratch.target)
                .env(PID_ENV, &pid_file)
                .env(PDFA_ENV, if pdfa { "1" } else { "0" });
            let outcome = self.runner.run(&spec)?;
            if outcome == Outcome::TimedOut {
                // Word runs under the COM launcher, outside the PowerShell process tree.
                if let Some(pid) = std::fs::read_to_string(&pid_file)
                    .ok()
                    .and_then(|raw| raw.trim().parse::<u32>().ok())
                {
                    self.runner.terminate(pid);
                }
            }
            require_success(outcome, LABEL)
        })
    }
}

/// `(Padrão)    REG_SZ    Word.Application.16` → `16`.
fn registered_version(stdout: &str) -> Option<String> {
    stdout
        .split_whitespace()
        .find_map(|token| token.strip_prefix("Word.Application."))
        .filter(|version| !version.is_empty())
        .map(str::to_string)
}

/// Base64 of the UTF-16LE script, as `powershell -EncodedCommand` takes it.
fn encode_command(script: &str) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let bytes: Vec<u8> = script.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = (u32::from(chunk[0]) << 16)
            | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8)
            | u32::from(*chunk.get(2).unwrap_or(&0));
        for (i, shift) in [18, 12, 6, 0].into_iter().enumerate() {
            if i <= chunk.len() {
                out.push(char::from(ALPHABET[((n >> shift) & 63) as usize]));
            } else {
                out.push('=');
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        CoreError,
        report_pdf::process::tests::{FakeRunner, exited, failed},
    };

    const PDF: &[u8] = b"%PDF-1.7\nconteudo\n%%EOF\n";

    fn env(spec: &CommandSpec, key: &str) -> PathBuf {
        spec.envs.iter().find(|(k, _)| k == key).map(|(_, v)| PathBuf::from(v)).expect(key)
    }

    fn converter(runner: FakeRunner) -> Word<FakeRunner> {
        Word { powershell: "powershell.exe".into(), version: "16".into(), runner }
    }

    #[test]
    fn locate_reads_the_com_registration() {
        let dir = tempfile::tempdir().expect("dir");
        let powershell = dir.path().join("powershell.exe");
        std::fs::write(&powershell, b"").expect("fake powershell");
        let runner = FakeRunner::default().then(|_| {
            Ok(exited(
                true,
                "\r\nHKEY_CLASSES_ROOT\\Word.Application\\CurVer\r\n    (Padrão)    REG_SZ    Word.Application.16\r\n",
            ))
        });

        let word =
            Word::locate(runner.clone(), "reg.exe".into(), powershell.clone()).expect("word");

        assert_eq!(word.info(), ConverterInfo::new(ConverterKind::Word, "16"));
        assert_eq!(runner.call(0).program, PathBuf::from("reg.exe"));
    }

    #[test]
    fn locate_finds_nothing_without_registration_or_powershell() {
        let dir = tempfile::tempdir().expect("dir");
        let powershell = dir.path().join("powershell.exe");
        assert!(
            Word::locate(FakeRunner::default(), "reg.exe".into(), powershell.clone()).is_none()
        );

        std::fs::write(&powershell, b"").expect("fake powershell");
        let unregistered = FakeRunner::default().then(|_| Ok(failed(1, "", "ERRO")));
        assert!(Word::locate(unregistered, "reg.exe".into(), powershell).is_none());
    }

    #[test]
    fn convert_passes_paths_by_environment_and_cleans_up() {
        let runner = FakeRunner::default().then(|spec| {
            assert_eq!(std::fs::read(env(spec, SOURCE_ENV)).expect("docx"), b"DOCX");
            std::fs::write(env(spec, TARGET_ENV), PDF).expect("pdf");
            Ok(exited(true, ""))
        });

        assert_eq!(converter(runner.clone()).convert(b"DOCX").expect("converted"), PDF);

        let spec = runner.call(0);
        assert!(spec.args.iter().any(|a| a == "-EncodedCommand"));
        assert!(!spec.args.iter().any(|a| a.to_string_lossy().contains("laudo")));
        assert!(!env(&spec, SOURCE_ENV).parent().expect("scratch").exists());
        assert!(runner.terminated.lock().expect("terminated").is_empty());
    }

    #[test]
    fn convert_pdfa_asks_word_for_iso_19005_1() {
        let write_pdf = |spec: &CommandSpec| {
            std::fs::write(env(spec, TARGET_ENV), PDF).expect("pdf");
            Ok(exited(true, ""))
        };
        let runner = FakeRunner::default().then(write_pdf).then(write_pdf);

        converter(runner.clone()).convert_pdfa(b"DOCX").expect("pdfa");
        converter(runner.clone()).convert(b"DOCX").expect("plain");

        assert_eq!(env(&runner.call(0), PDFA_ENV), PathBuf::from("1"));
        assert_eq!(env(&runner.call(1), PDFA_ENV), PathBuf::from("0"));
        assert!(SCRIPT.contains("AIMOB_PDF_PDFA"));
        assert_eq!(ConverterKind::Word.pdfa_flavour(), crate::report_pdf::PdfaFlavour::Pdfa1b);
    }

    #[test]
    fn convert_ends_the_word_instance_it_started_when_time_runs_out() {
        let runner = FakeRunner::default().then(|spec| {
            std::fs::write(env(spec, PID_ENV), "4242\r\n").expect("pid");
            Ok(Outcome::TimedOut)
        });

        let err = converter(runner.clone()).convert(b"DOCX").expect_err("timeout");

        assert!(matches!(&err, CoreError::Storage(msg) if msg.contains("foi encerrado")), "{err}");
        assert_eq!(*runner.terminated.lock().expect("terminated"), vec![4242]);
    }

    #[test]
    fn convert_reports_a_word_error() {
        let runner =
            FakeRunner::default().then(|_| Ok(failed(1, "", "Exception calling \"Open\"")));
        let err = converter(runner.clone()).convert(b"DOCX").expect_err("failed");
        assert!(matches!(&err, CoreError::Storage(msg) if msg.contains("Open")), "{err}");
        assert!(runner.terminated.lock().expect("terminated").is_empty());
    }

    #[test]
    fn encode_command_is_base64_of_utf16le() {
        assert_eq!(encode_command("a"), "YQA=");
        assert_eq!(encode_command("ab"), "YQBiAA==");
        assert_eq!(encode_command("abc"), "YQBiAGMA");
    }

    /// Real conversion; run with `cargo test -p aimob-core -- --ignored word_converts`.
    #[test]
    #[ignore = "exige o Microsoft Word instalado; avisa e sai quando não houver"]
    fn word_converts_a_real_docx() {
        let Some(converter) = Word::detect() else {
            eprintln!("AVISO: Microsoft Word não encontrado; conversão real não testada.");
            return;
        };
        let pdf = converter.convert(&crate::report_pdf::tests::sample_docx()).expect("converted");
        crate::report_pdf::validate_pdf(&pdf).expect("valid pdf");
    }

    /// Real PDF/A-1b checked by a real veraPDF; run with
    /// `cargo test -p aimob-core -- --ignored word_pdfa_1b`.
    #[test]
    #[ignore = "exige o Microsoft Word e o veraPDF (com Java) instalados; avisa e sai sem eles"]
    fn word_pdfa_1b_is_conforming_for_verapdf() {
        use crate::report_pdf::{PdfaFlavour, PdfaValidator, VeraPdf};
        let Some(converter) = Word::detect() else {
            eprintln!("AVISO: Microsoft Word não encontrado; PDF/A-1b real não testado.");
            return;
        };
        let Some(validator) = VeraPdf::detect() else {
            eprintln!("AVISO: veraPDF ou Java não encontrado; validação real não testada.");
            return;
        };
        let pdf = converter.convert_pdfa(&crate::report_pdf::tests::sample_docx()).expect("pdfa");
        let verdict = validator.validate(&pdf, PdfaFlavour::Pdfa1b).expect("verdict");
        assert!(verdict.compliant, "{}", String::from_utf8_lossy(&verdict.report));
    }
}
