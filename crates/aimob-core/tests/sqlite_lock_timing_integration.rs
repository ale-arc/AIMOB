//! Lock timing of the shared SQLite connection reaches the diagnostic log only above the
//! threshold (#814).

use aimob_core::{
    SqliteStore,
    ports::LocalProfileRepo,
    sqlite::{LOCK_TIMING_TARGET, LOCK_TIMING_THRESHOLD},
};
use std::{
    io,
    sync::{Arc, Barrier, Mutex},
    thread,
    time::Duration,
};
use tracing_subscriber::fmt::MakeWriter;

/// Collects every formatted event written by the subscriber installed for one test thread.
#[derive(Clone, Default)]
struct Captured(Arc<Mutex<Vec<u8>>>);

impl Captured {
    fn lines(&self) -> Vec<String> {
        let bytes = self.0.lock().expect("captured log").clone();
        String::from_utf8(bytes).expect("utf-8 log").lines().map(str::to_owned).collect()
    }
}

impl io::Write for Captured {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.lock().expect("captured log").extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl<'a> MakeWriter<'a> for Captured {
    type Writer = Captured;

    fn make_writer(&'a self) -> Self::Writer {
        self.clone()
    }
}

/// Runs `body` with a thread-local subscriber and returns the lock timing events it emitted.
fn capture(body: impl FnOnce()) -> Vec<String> {
    let captured = Captured::default();
    let subscriber = tracing_subscriber::fmt()
        .with_writer(captured.clone())
        .with_ansi(false)
        .with_max_level(tracing::Level::TRACE)
        .finish();
    tracing::subscriber::with_default(subscriber, body);
    captured.lines().into_iter().filter(|line| line.contains(LOCK_TIMING_TARGET)).collect()
}

fn longer_than_threshold() -> Duration {
    LOCK_TIMING_THRESHOLD * 3
}

#[test]
fn contended_lock_logs_wait_with_the_calling_operation() {
    let store = Arc::new(SqliteStore::open_in_memory().expect("store"));
    let locked = Arc::new(Barrier::new(2));
    let holder = {
        let store = Arc::clone(&store);
        let locked = Arc::clone(&locked);
        thread::spawn(move || {
            let _conn = store.connection().expect("conn");
            locked.wait();
            thread::sleep(longer_than_threshold());
        })
    };
    locked.wait();

    let events = capture(|| {
        store.get_local_profile().expect("profile");
    });
    holder.join().expect("holder thread");

    let wait = events.iter().find(|line| line.contains("wait_ms")).expect("wait event");
    assert!(wait.contains("WARN"), "espera acima do limiar sai como aviso: {wait}");
    let wait_ms: u64 = field(wait, "wait_ms").parse().expect("wait_ms numérico");
    assert!(
        wait_ms >= u64::try_from(LOCK_TIMING_THRESHOLD.as_millis()).expect("ms"),
        "wait_ms {wait_ms} abaixo do limiar: {wait}"
    );
    let caller = field(wait, "caller");
    assert!(caller.contains("mod.rs"), "caller aponta para a operação do store: {wait}");
    assert!(!caller.contains("connection.rs"), "caller não fica no módulo de conexão: {wait}");
}

#[test]
fn short_uncontended_operation_logs_nothing() {
    let store = SqliteStore::open_in_memory().expect("store");

    let events = capture(|| {
        store.get_local_profile().expect("profile");
    });

    assert!(events.is_empty(), "nenhum evento abaixo do limiar: {events:?}");
}

#[test]
fn long_held_guard_logs_hold_time() {
    let store = SqliteStore::open_in_memory().expect("store");

    let events = capture(|| {
        let _conn = store.connection().expect("conn");
        thread::sleep(longer_than_threshold());
    });

    let held = events.iter().find(|line| line.contains("held_ms")).expect("held event");
    let held_ms: u64 = field(held, "held_ms").parse().expect("held_ms numérico");
    assert!(
        held_ms >= u64::try_from(LOCK_TIMING_THRESHOLD.as_millis()).expect("ms"),
        "held_ms {held_ms} abaixo do limiar: {held}"
    );
    assert!(
        field(held, "caller").contains("sqlite_lock_timing_integration.rs"),
        "caller aponta para quem pegou a conexão: {held}"
    );
}

/// Reads `name=value` from one formatted event line.
fn field<'a>(line: &'a str, name: &str) -> &'a str {
    let start = line.find(&format!("{name}=")).unwrap_or_else(|| panic!("{name} ausente: {line}"))
        + name.len()
        + 1;
    line[start..].split_whitespace().next().unwrap_or_default()
}
