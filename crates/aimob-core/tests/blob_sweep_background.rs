//! The orphan sweep after an appraisal deletion runs in the background (#72, ADR 0046): the
//! deletion returns once committed, the sweep removes what no record cites afterwards, and
//! deletions that arrive during a sweep schedule at most one more. A sweep the closing cuts short
//! leaves the rest to the next one (#110).

use aimob_core::{
    AppraisalService, AttachEvidenceInput, CoreError, LocalFsBlobStore, Result, SqliteStore,
    domain::Document,
    models::Artifact,
    ports::{BlobKey, BlobStore},
};
use serde_json::json;
use std::{
    path::{Path, PathBuf},
    sync::{
        Arc, Condvar, Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};
use tempfile::tempdir;
use uuid::Uuid;

const PATIENCE: Duration = Duration::from_secs(10);

/// Holds every sweep at its listing until the test opens the gate, and counts the sweeps.
#[derive(Default)]
struct SweepGate {
    open: Mutex<bool>,
    opened: Condvar,
    listings: AtomicUsize,
    fail: AtomicBool,
    /// Removals allowed before the sweep thread dies as if the application closed; `None` allows all.
    removals_left: Mutex<Option<usize>>,
}

impl SweepGate {
    fn open(&self) {
        *self.open.lock().expect("gate") = true;
        self.opened.notify_all();
    }

    fn wait_for_listings(&self, count: usize) {
        let start = Instant::now();
        while self.listings.load(Ordering::SeqCst) < count {
            assert!(start.elapsed() < PATIENCE, "a varredura em segundo plano não começou");
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

struct GatedBlobs {
    inner: LocalFsBlobStore,
    gate: Arc<SweepGate>,
}

impl BlobStore for GatedBlobs {
    fn put(&self, extension: &str, media_type: &str, bytes: &[u8]) -> Result<Artifact> {
        self.inner.put(extension, media_type, bytes)
    }

    fn get(&self, artifact: &Artifact) -> Result<Vec<u8>> {
        self.inner.get(artifact)
    }

    fn list(&self) -> Result<Vec<BlobKey>> {
        self.gate.listings.fetch_add(1, Ordering::SeqCst);
        let open = self.gate.open.lock().expect("gate");
        drop(self.gate.opened.wait_while(open, |open| !*open).expect("gate"));
        if self.gate.fail.load(Ordering::SeqCst) {
            return Err(CoreError::Storage("listagem indisponível".into()));
        }
        self.inner.list()
    }

    fn remove(&self, key: &BlobKey) -> Result<()> {
        if let Some(left) = self.gate.removals_left.lock().expect("limit").as_mut() {
            assert!(*left > 0, "aplicativo fechado no meio da varredura");
            *left -= 1;
        }
        self.inner.remove(key)
    }
}

type GatedService = AppraisalService<SqliteStore, GatedBlobs>;

fn gated_service(dir: &Path) -> (GatedService, Arc<SweepGate>) {
    let gate = Arc::new(SweepGate::default());
    let blobs = GatedBlobs {
        inner: LocalFsBlobStore::new(dir.join("blobs")).expect("blobs"),
        gate: Arc::clone(&gate),
    };
    (AppraisalService::new(SqliteStore::open(dir.join("aimob.db")).expect("sqlite"), blobs), gate)
}

fn document(subject_id: Uuid) -> Document {
    let sample: Vec<_> = (0..12)
        .map(|i| {
            json!({
                "id": format!("E-{i}"),
                "values": { "area": 60.0 + f64::from(i) * 5.0, "unit_price": 7000.0 + f64::from(i) * 40.0 },
                "excluded": false,
                "justification": "",
                "source": "Pesquisa de mercado"
            })
        })
        .collect();
    serde_json::from_value(json!({
        "title": "Apartamento Asa Norte",
        "purpose": "Determinação de valor de mercado",
        "objective": "Avaliação de imóvel urbano",
        "baseDate": "2026-11-21",
        "dependent": { "key": "unit_price", "label": "Valor unitário", "unit": "R$/m²", "representation": "quantitative" },
        "variables": [ { "key": "area", "label": "Área privativa", "unit": "m²", "representation": "quantitative" } ],
        "subjects": [ { "id": subject_id, "designation": "Unidade 302", "values": { "area": 85.0 } } ],
        "sample": sample,
        "independentVariables": ["area"],
        "transformations": { "area": "identity" },
        "dependentTransformation": "identity",
        "confidenceLevel": 0.8,
        "factors": null
    }))
    .expect("valid document")
}

/// Creates an appraisal citing one photo and returns its id and the photo's path on disk.
fn appraisal_with_photo(service: &GatedService, dir: &Path, photo: &str) -> (Uuid, PathBuf) {
    let subject = Uuid::new_v4();
    let created = service.create_appraisal(document(subject)).expect("create");
    let evidence = service
        .attach_evidence(
            created.id,
            AttachEvidenceInput {
                expected_revision: created.revision,
                subject_ids: vec![subject],
                origin: "Fotografia de fachada".into(),
                original_name: format!("{photo}.png"),
                media_type: "image/png".into(),
                bytes: [&b"\x89PNG\r\n\x1a\n"[..], photo.as_bytes()].concat(),
            },
        )
        .expect("attach");
    let path = dir.join("blobs").join(&evidence.artifact.path);
    assert!(path.exists(), "{}", path.display());
    (created.id, path)
}

/// Deletes on another thread and fails, instead of hanging, if the deletion waits for the sweep.
fn delete_without_waiting_for_the_sweep(service: &GatedService, gate: &SweepGate, id: Uuid) {
    std::thread::scope(|scope| {
        let (done, returned) = mpsc::channel();
        scope.spawn(move || done.send(service.delete_appraisal(id)).expect("report"));
        let outcome = returned.recv_timeout(PATIENCE);
        // Lets a deletion that did wait finish, so the scope can end and the test report.
        if outcome.is_err() {
            gate.open();
        }
        outcome.expect("a exclusão esperou a varredura").expect("delete");
    });
}

#[test]
fn deletion_returns_before_the_sweep_which_then_removes_only_unreferenced_files() {
    let dir = tempdir().expect("tempdir");
    let (service, gate) = gated_service(dir.path());
    let (doomed, doomed_photo) = appraisal_with_photo(&service, dir.path(), "fachada-excluida");
    let (_kept, kept_photo) = appraisal_with_photo(&service, dir.path(), "fachada-mantida");

    delete_without_waiting_for_the_sweep(&service, &gate, doomed);

    assert!(doomed_photo.exists(), "a varredura ainda está retida e nada saiu");
    gate.open();
    service.wait_for_orphan_sweep();
    assert!(!doomed_photo.exists(), "a foto sem referência deveria ter saído");
    assert!(kept_photo.exists(), "a foto que outra avaliação cita não pode sair");
}

#[test]
fn deletions_during_a_sweep_schedule_at_most_one_more() {
    let dir = tempdir().expect("tempdir");
    let (service, gate) = gated_service(dir.path());
    let cases: Vec<_> = ["primeira", "segunda", "terceira"]
        .into_iter()
        .map(|photo| appraisal_with_photo(&service, dir.path(), photo))
        .collect();

    delete_without_waiting_for_the_sweep(&service, &gate, cases[0].0);
    gate.wait_for_listings(1);
    delete_without_waiting_for_the_sweep(&service, &gate, cases[1].0);
    delete_without_waiting_for_the_sweep(&service, &gate, cases[2].0);
    gate.open();
    service.wait_for_orphan_sweep();

    assert_eq!(gate.listings.load(Ordering::SeqCst), 2, "duas varreduras, não três");
    for (_, photo) in &cases {
        assert!(!photo.exists(), "{}", photo.display());
    }
}

#[test]
fn a_failed_background_sweep_keeps_the_deletion_and_the_next_one_runs() {
    let dir = tempdir().expect("tempdir");
    let (service, gate) = gated_service(dir.path());
    let (doomed, photo) = appraisal_with_photo(&service, dir.path(), "fachada");
    gate.fail.store(true, Ordering::SeqCst);
    gate.open();

    service.delete_appraisal(doomed).expect("a exclusão gravada não falha com a varredura");
    service.wait_for_orphan_sweep();
    assert!(matches!(service.get_appraisal(doomed), Err(CoreError::NotFound(_))));
    assert!(photo.exists(), "a varredura falhou e nada saiu");

    gate.fail.store(false, Ordering::SeqCst);
    service.request_orphan_sweep();
    service.wait_for_orphan_sweep();
    assert!(!photo.exists(), "a varredura seguinte recolhe o que a falha deixou");
}

#[test]
fn a_sweep_cut_short_by_closing_removes_nothing_referenced_and_the_next_opening_finishes_it() {
    let dir = tempdir().expect("tempdir");
    let (service, gate) = gated_service(dir.path());
    let doomed: Vec<_> = ["primeira", "segunda", "terceira"]
        .into_iter()
        .map(|photo| appraisal_with_photo(&service, dir.path(), photo))
        .collect();
    let (_kept, kept_photo) = appraisal_with_photo(&service, dir.path(), "fachada-mantida");

    for (id, _) in &doomed {
        delete_without_waiting_for_the_sweep(&service, &gate, *id);
    }
    *gate.removals_left.lock().expect("limit") = Some(1);
    gate.open();
    service.wait_for_orphan_sweep();

    let left = || doomed.iter().filter(|(_, photo)| photo.exists()).count();
    assert_eq!(left(), 2, "a varredura parou depois do primeiro arquivo");
    assert!(kept_photo.exists(), "a interrupção não remove o que um registro cita");
    drop(service);

    let reopened = AppraisalService::new(
        SqliteStore::open(dir.path().join("aimob.db")).expect("sqlite"),
        LocalFsBlobStore::new(dir.path().join("blobs")).expect("blobs"),
    );
    assert_eq!(reopened.sweep_orphan_blobs().expect("sweep"), 2);
    assert_eq!(left(), 0, "a varredura seguinte termina o trabalho");
    assert!(kept_photo.exists(), "a foto citada continua");
}
