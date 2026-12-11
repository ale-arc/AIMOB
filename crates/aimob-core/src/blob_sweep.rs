//! Removal of stored files that no record references (ADR 0046). Storage is addressed by
//! content, so a file belongs to whatever rows cite its digest, never to one appraisal.

use crate::{
    Result,
    models::Artifact,
    ports::{AppraisalStore, BlobStore},
    service::AppraisalService,
};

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
        let _shared = self.blob_gate.read().unwrap_or_else(std::sync::PoisonError::into_inner);
        let artifact = self.blobs.put(extension, media_type, bytes)?;
        record(artifact)
    }

    /// [`Self::store_blob_then`] for a record citing a second, optional blob; both are stored
    /// under the same hold of the gate (taking it twice could wait on a queued sweep).
    pub(crate) fn store_blob_pair_then<T>(
        &self,
        first: (&str, &str, &[u8]),
        second: Option<(&str, &str, &[u8])>,
        record: impl FnOnce(Artifact, Option<Artifact>) -> Result<T>,
    ) -> Result<T> {
        let _shared = self.blob_gate.read().unwrap_or_else(std::sync::PoisonError::into_inner);
        let (extension, media_type, bytes) = first;
        let first = self.blobs.put(extension, media_type, bytes)?;
        let second = second
            .map(|(extension, media_type, bytes)| self.blobs.put(extension, media_type, bytes))
            .transpose()?;
        record(first, second)
    }

    /// Removes every stored file whose digest no record cites and returns how many went.
    /// Runs after an appraisal is deleted and when the application opens, which also catches
    /// what a crash between the deletion commit and the removal left behind.
    pub fn sweep_orphan_blobs(&self) -> Result<usize> {
        let _exclusive = self.blob_gate.write().unwrap_or_else(std::sync::PoisonError::into_inner);
        let referenced = self.store.referenced_digests()?;
        let mut removed = 0;
        let mut first_error = None;
        for key in self.blobs.list()? {
            if referenced.contains(&key.sha256) {
                continue;
            }
            match self.blobs.remove(&key) {
                Ok(()) => removed += 1,
                Err(err) => {
                    first_error.get_or_insert(err);
                }
            }
        }
        first_error.map_or(Ok(removed), Err)
    }
}
