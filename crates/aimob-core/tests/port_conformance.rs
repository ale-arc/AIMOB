//! The current adapters against the port conformance suites (#809). A new adapter of
//! `AppraisalStore` or `BlobStore` passes the same suites; see `aimob_core::conformance`.

mod sqlite_store {
    use aimob_core::SqliteStore;

    aimob_core::appraisal_store_conformance!(
        || SqliteStore::open_in_memory().expect("SQLite em memória")
    );
}

mod local_fs_blob_store {
    use aimob_core::{BlobKey, LocalFsBlobStore, conformance::blob_store::BlobFixture};
    use tempfile::TempDir;

    struct LocalFs {
        dir: TempDir,
        store: LocalFsBlobStore,
    }

    impl BlobFixture for LocalFs {
        type Store = LocalFsBlobStore;

        fn store(&self) -> &LocalFsBlobStore {
            &self.store
        }

        fn overwrite(&self, key: &BlobKey, bytes: &[u8]) {
            let path =
                self.dir.path().join("sha256").join(format!("{}.{}", key.sha256, key.extension));
            std::fs::write(path, bytes).expect("adulterar blob");
        }
    }

    fn fixture() -> LocalFs {
        let dir = tempfile::tempdir().expect("tempdir");
        let store = LocalFsBlobStore::new(dir.path()).expect("blob store");
        LocalFs { dir, store }
    }

    aimob_core::blob_store_conformance!(fixture);
}
