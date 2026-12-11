//! Removal of stored files that no record references (ADR 0046). Storage is addressed by
//! content, so a file belongs to whatever rows cite its digest, never to one appraisal.
//!
//! The sweep that follows a deletion or the opening runs on a thread of its own (#72): one at a
//! time, and requests that arrive during a sweep coalesce into at most one more.

use crate::{
    Result,
    models::Artifact,
    ports::{AppraisalStore, BlobStore},
    service::AppraisalService,
};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, RwLock};

/// Shared while a blob is stored and its reference committed; exclusive while orphans are swept,
/// so a sweep never sees a stored file before the row that references it.
pub(crate) type BlobGate = Arc<RwLock<()>>;

/// Whether a background sweep is running and whether another was asked for meanwhile.
#[derive(Default)]
pub(crate) struct SweepSchedule {
    state: Mutex<SweepState>,
    idle: Condvar,
}

#[derive(Default)]
struct SweepState {
    running: bool,
    pending: bool,
}

impl SweepSchedule {
    fn state(&self) -> MutexGuard<'_, SweepState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Marks a sweep as wanted; true when the caller must start the thread that runs it.
    fn request(&self) -> bool {
        let mut state = self.state();
        if state.running {
            state.pending = true;
            return false;
        }
        state.running = true;
        true
    }

    /// Takes the request that arrived during the last sweep, or marks the schedule idle.
    fn next(&self) -> bool {
        let mut state = self.state();
        if std::mem::take(&mut state.pending) {
            return true;
        }
        self.stop(&mut state);
        false
    }

    fn stop(&self, state: &mut SweepState) {
        state.running = false;
        state.pending = false;
        self.idle.notify_all();
    }

    fn wait_idle(&self) {
        let state = self.state();
        drop(
            self.idle
                .wait_while(state, |state| state.running)
                .unwrap_or_else(PoisonError::into_inner),
        );
    }
}

/// Leaves the schedule idle if the sweep thread ends by a panic, so no waiter blocks forever.
struct IdleOnUnwind<'a>(&'a SweepSchedule);

impl Drop for IdleOnUnwind<'_> {
    fn drop(&mut self) {
        if std::thread::panicking() {
            self.0.stop(&mut self.0.state());
        }
    }
}

fn sweep<S: AppraisalStore, B: BlobStore>(
    store: &S,
    blobs: &B,
    gate: &RwLock<()>,
) -> Result<usize> {
    let _exclusive = gate.write().unwrap_or_else(PoisonError::into_inner);
    let referenced = store.referenced_digests()?;
    let mut removed = 0;
    let mut first_error = None;
    for key in blobs.list()? {
        if referenced.contains(&key.sha256) {
            continue;
        }
        match blobs.remove(&key) {
            Ok(()) => removed += 1,
            Err(err) => {
                first_error.get_or_insert(err);
            }
        }
    }
    first_error.map_or(Ok(removed), Err)
}

impl<S: AppraisalStore, B: BlobStore> AppraisalService<S, B> {
    /// Stores bytes and commits the record that references them as one step for the sweep:
    /// between `put` and `record` the file exists with no row citing it yet.
    pub(crate) fn store_blob_then<T>(
        &self,
        extension: &str,
        media_type: &str,
        bytes: &[u8],
        record: impl FnOnce(Artifact) -> Result<T>,
    ) -> Result<T> {
        let _shared = self.blob_gate.read().unwrap_or_else(PoisonError::into_inner);
        let artifact = self.blobs.put(extension, media_type, bytes)?;
        record(artifact)
    }

    /// Removes every stored file whose digest no record cites and returns how many went, on the
    /// caller's thread. The deletion and the opening ask for it in the background instead
    /// (`request_orphan_sweep`).
    pub fn sweep_orphan_blobs(&self) -> Result<usize> {
        sweep(&*self.store, &*self.blobs, &self.blob_gate)
    }

    /// Waits until no background sweep is running or scheduled.
    pub fn wait_for_orphan_sweep(&self) {
        self.sweeps.wait_idle();
    }
}

impl<S: AppraisalStore + 'static, B: BlobStore + 'static> AppraisalService<S, B> {
    /// Sweeps orphan files on a thread of its own and returns at once. A request made while a
    /// sweep runs schedules one more after it, never more than one; a failure goes to the log,
    /// and the next request (the next deletion or opening) tries again.
    pub fn request_orphan_sweep(&self) {
        if !self.sweeps.request() {
            return;
        }
        let (store, blobs) = (Arc::clone(&self.store), Arc::clone(&self.blobs));
        let (gate, sweeps) = (Arc::clone(&self.blob_gate), Arc::clone(&self.sweeps));
        let started = std::thread::Builder::new().name("aimob-varredura".into()).spawn(move || {
            let _idle = IdleOnUnwind(&sweeps);
            loop {
                if let Err(err) = sweep(&*store, &*blobs, &gate) {
                    tracing::warn!(error = %err, "falha ao remover arquivos sem referência");
                }
                if !sweeps.next() {
                    break;
                }
            }
        });
        if let Err(err) = started {
            tracing::warn!(error = %err, "falha ao iniciar a remoção de arquivos sem referência");
            self.sweeps.stop(&mut self.sweeps.state());
        }
    }
}
