//! Bounded external processes: the seam between the converter adapters and the operating system.

use crate::{CoreError, Result};
use std::{
    ffi::OsString,
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::PathBuf,
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant},
};

const POLL_INTERVAL: Duration = Duration::from_millis(50);
const MAX_CAPTURED_BYTES: u64 = 64 * 1024;

/// One external program invocation with its time limit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommandSpec {
    pub program: PathBuf,
    pub args: Vec<OsString>,
    /// Extra environment variables: how paths reach a script without being spliced into it.
    pub envs: Vec<(String, OsString)>,
    pub timeout: Duration,
    /// Most bytes kept of each output stream; the rest is dropped.
    pub capture_limit: u64,
}

impl CommandSpec {
    pub fn new(program: impl Into<PathBuf>, timeout: Duration) -> Self {
        Self {
            program: program.into(),
            args: Vec::new(),
            envs: Vec::new(),
            timeout,
            capture_limit: MAX_CAPTURED_BYTES,
        }
    }

    /// Keeps up to `bytes` of each output stream (a report printed on stdout, for instance).
    pub fn capture_up_to(mut self, bytes: u64) -> Self {
        self.capture_limit = bytes;
        self
    }

    pub fn arg(mut self, arg: impl Into<OsString>) -> Self {
        self.args.push(arg.into());
        self
    }

    pub fn args<const N: usize>(self, args: [&str; N]) -> Self {
        args.into_iter().fold(self, CommandSpec::arg)
    }

    pub fn env(mut self, key: &str, value: impl Into<OsString>) -> Self {
        self.envs.push((key.into(), value.into()));
        self
    }
}

/// How an invocation ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Exited {
        success: bool,
        /// Exit code; `None` when the process was ended by a signal.
        code: Option<i32>,
        stdout: String,
        stderr: String,
    },
    /// The time limit passed; the process (and, on Windows, its children) was ended.
    TimedOut,
}

/// Runs external programs. The system implementation is [`SystemRunner`]; adapter tests use a
/// double, so they never depend on a converter being installed.
pub trait ProcessRunner: Send + Sync {
    /// Runs `spec` to completion or until its time limit; `Err` only when it cannot start.
    fn run(&self, spec: &CommandSpec) -> Result<Outcome>;

    /// Ends a process this module did not spawn itself (a COM server, for instance).
    fn terminate(&self, pid: u32);
}

/// [`ProcessRunner`] over `std::process`, with no console window on Windows and output captured
/// in anonymous temporary files (no pipe a grandchild could keep open).
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemRunner;

impl ProcessRunner for SystemRunner {
    fn run(&self, spec: &CommandSpec) -> Result<Outcome> {
        let mut stdout = tempfile::tempfile()?;
        let mut stderr = tempfile::tempfile()?;
        let mut command = Command::new(&spec.program);
        command
            .args(&spec.args)
            .envs(spec.envs.iter().map(|(k, v)| (k, v)))
            .stdin(Stdio::null())
            .stdout(Stdio::from(stdout.try_clone()?))
            .stderr(Stdio::from(stderr.try_clone()?));
        hide_console(&mut command);
        let mut child = command.spawn().map_err(|err| {
            CoreError::storage(format!(
                "Não foi possível iniciar {}: {err}",
                spec.program.display()
            ))
        })?;

        let deadline = Instant::now() + spec.timeout;
        loop {
            if let Some(status) = child.try_wait()? {
                return Ok(Outcome::Exited {
                    success: status.success(),
                    code: status.code(),
                    stdout: read_captured(&mut stdout, spec.capture_limit)?,
                    stderr: read_captured(&mut stderr, spec.capture_limit)?,
                });
            }
            if Instant::now() >= deadline {
                end_tree(&mut child);
                return Ok(Outcome::TimedOut);
            }
            thread::sleep(POLL_INTERVAL);
        }
    }

    fn terminate(&self, pid: u32) {
        kill_pid_tree(pid);
    }
}

fn read_captured(file: &mut File, limit: u64) -> Result<String> {
    file.seek(SeekFrom::Start(0))?;
    let mut bytes = Vec::new();
    file.take(limit).read_to_end(&mut bytes)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// Ends the child and, on Windows, every process it started (`soffice.exe` → `soffice.bin`).
fn end_tree(child: &mut Child) {
    kill_pid_tree(child.id());
    let _ = child.kill();
    let _ = child.wait();
}

#[cfg(windows)]
fn kill_pid_tree(pid: u32) {
    // The system copy, not whatever `taskkill` comes first on PATH.
    let taskkill = std::env::var_os("SystemRoot")
        .map(|root| PathBuf::from(root).join("System32").join("taskkill.exe"))
        .unwrap_or_else(|| PathBuf::from("taskkill.exe"));
    let mut command = Command::new(taskkill);
    command
        .args(["/PID", &pid.to_string(), "/T", "/F"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    hide_console(&mut command);
    let _ = command.status();
}

#[cfg(not(windows))]
fn kill_pid_tree(pid: u32) {
    let _ = Command::new("kill")
        .args(["-KILL", &pid.to_string()])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

#[cfg(windows)]
fn hide_console(command: &mut Command) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    command.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(windows))]
fn hide_console(_command: &mut Command) {}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::{
        collections::VecDeque,
        sync::{Arc, Mutex},
    };

    const HELPER: &str = "report_pdf::process::tests::helper_process";
    const HELPER_MODE: &str = "AIMOB_TEST_HELPER_MODE";

    /// The test binary itself is the fake executable: it reruns only [`helper_process`].
    fn helper(mode: &str, timeout: Duration) -> CommandSpec {
        let exe = std::env::current_exe().expect("test binary");
        CommandSpec::new(exe, timeout)
            .arg("--exact")
            .arg(HELPER)
            .arg("--ignored")
            .arg("--nocapture")
            .arg("--test-threads=1")
            .env(HELPER_MODE, mode)
    }

    #[test]
    #[ignore = "processo auxiliar: só roda chamado pelos testes do SystemRunner"]
    fn helper_process() {
        match std::env::var(HELPER_MODE).as_deref() {
            Ok("echo") => println!("saída-do-auxiliar"),
            Ok("fail") => {
                eprintln!("erro-do-auxiliar");
                std::process::exit(3);
            }
            Ok("hang") => thread::sleep(Duration::from_secs(300)),
            _ => {}
        }
    }

    #[test]
    fn system_runner_captures_output_of_a_finished_process() {
        let outcome = SystemRunner.run(&helper("echo", Duration::from_secs(60))).expect("run");
        let Outcome::Exited { success, stdout, .. } = outcome else { panic!("{outcome:?}") };
        assert!(success);
        assert!(stdout.contains("saída-do-auxiliar"), "{stdout}");
    }

    #[test]
    fn system_runner_reports_a_failing_process() {
        let outcome = SystemRunner.run(&helper("fail", Duration::from_secs(60))).expect("run");
        let Outcome::Exited { success, code, stderr, .. } = outcome else { panic!("{outcome:?}") };
        assert!(!success);
        assert_eq!(code, Some(3));
        assert!(stderr.contains("erro-do-auxiliar"), "{stderr}");
    }

    #[test]
    fn system_runner_keeps_output_up_to_the_capture_limit() {
        let spec = helper("echo", Duration::from_secs(60)).capture_up_to(4);
        let outcome = SystemRunner.run(&spec).expect("run");
        let Outcome::Exited { stdout, .. } = outcome else { panic!("{outcome:?}") };
        assert!(stdout.len() <= 4, "{stdout}");
    }

    #[test]
    fn system_runner_ends_a_hung_process_at_the_time_limit() {
        let started = Instant::now();
        let outcome = SystemRunner.run(&helper("hang", Duration::from_secs(1))).expect("run");
        assert_eq!(outcome, Outcome::TimedOut);
        assert!(started.elapsed() < Duration::from_secs(60), "{:?}", started.elapsed());
    }

    #[test]
    fn system_runner_refuses_a_missing_program() {
        let spec = CommandSpec::new("aimob-programa-que-nao-existe", Duration::from_secs(5));
        assert!(matches!(SystemRunner.run(&spec), Err(CoreError::Storage(_))));
    }

    type Effect = Box<dyn FnOnce(&CommandSpec) -> Result<Outcome> + Send>;

    /// Scripted [`ProcessRunner`]: each call pops the next effect and records the spec.
    #[derive(Clone, Default)]
    pub(crate) struct FakeRunner {
        effects: Arc<Mutex<VecDeque<Effect>>>,
        pub(crate) calls: Arc<Mutex<Vec<CommandSpec>>>,
        pub(crate) terminated: Arc<Mutex<Vec<u32>>>,
    }

    impl FakeRunner {
        pub(crate) fn then(
            self,
            effect: impl FnOnce(&CommandSpec) -> Result<Outcome> + Send + 'static,
        ) -> Self {
            self.effects.lock().expect("effects").push_back(Box::new(effect));
            self
        }

        pub(crate) fn call(&self, index: usize) -> CommandSpec {
            self.calls.lock().expect("calls")[index].clone()
        }
    }

    impl ProcessRunner for FakeRunner {
        fn run(&self, spec: &CommandSpec) -> Result<Outcome> {
            self.calls.lock().expect("calls").push(spec.clone());
            let effect =
                self.effects.lock().expect("effects").pop_front().expect("unexpected process run");
            effect(spec)
        }

        fn terminate(&self, pid: u32) {
            self.terminated.lock().expect("terminated").push(pid);
        }
    }

    pub(crate) fn exited(success: bool, stdout: &str) -> Outcome {
        let code = Some(if success { 0 } else { 1 });
        Outcome::Exited { success, code, stdout: stdout.into(), stderr: String::new() }
    }

    pub(crate) fn failed(code: i32, stdout: &str, stderr: &str) -> Outcome {
        Outcome::Exited {
            success: false,
            code: Some(code),
            stdout: stdout.into(),
            stderr: stderr.into(),
        }
    }
}
