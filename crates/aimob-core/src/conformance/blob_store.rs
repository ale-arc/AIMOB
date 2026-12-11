//! Guarantees of [`BlobStore`] the domain depends on, checked against the trait only.

use crate::{BlobKey, BlobStore, CoreError, Result, blobs::sha256_hex, models::Artifact};

/// An empty blob store under test, plus the one capability the port does not offer: changing
/// stored bytes behind its back, to prove that `get` notices.
pub trait BlobFixture {
    type Store: BlobStore;

    fn store(&self) -> &Self::Store;

    /// Replaces the bytes stored under `key`, bypassing the store.
    fn overwrite(&self, key: &BlobKey, bytes: &[u8]);
}

const PDF: &[u8] = b"%PDF-1.7 conformidade";
const PNG: &[u8] = b"\x89PNG\r\n\x1a\nconformidade";

fn key(artifact: &Artifact, extension: &str) -> BlobKey {
    BlobKey { sha256: artifact.sha256.clone(), extension: extension.into() }
}

#[track_caller]
fn assert_kind<T: std::fmt::Debug>(result: Result<T>, kind: fn(&CoreError) -> bool, what: &str) {
    assert!(result.as_ref().is_err_and(kind), "{what}: veio {result:?}");
}

/// `put` addresses bytes by their SHA-256, and `get` and `list` return them as written.
pub fn put_addresses_by_sha256_and_round_trips<F: BlobFixture>(make: &impl Fn() -> F) {
    let fixture = make();
    let store = fixture.store();
    let pdf = store.put("pdf", "application/pdf", PDF).expect("put PDF");
    let png = store.put("png", "image/png", PNG).expect("put PNG");

    assert_eq!(pdf.sha256, sha256_hex(PDF));
    assert_eq!(pdf.path, format!("sha256/{}.pdf", pdf.sha256));
    assert_eq!(pdf.size_bytes, PDF.len());
    assert_eq!(pdf.media_type, "application/pdf");
    assert_eq!(store.get(&pdf).expect("get PDF"), PDF);
    assert_eq!(store.get(&png).expect("get PNG"), PNG);

    let mut expected = vec![key(&pdf, "pdf"), key(&png, "png")];
    expected.sort();
    let mut listed = store.list().expect("list");
    listed.sort();
    assert_eq!(listed, expected);
}

/// Putting the same bytes again returns the same descriptor and stores nothing new.
pub fn put_is_idempotent<F: BlobFixture>(make: &impl Fn() -> F) {
    let fixture = make();
    let store = fixture.store();
    let first = store.put("pdf", "application/pdf", PDF).expect("primeiro put");
    let second = store.put("pdf", "application/pdf", PDF).expect("segundo put");
    assert_eq!(first, second);
    assert_eq!(store.list().expect("list"), [key(&first, "pdf")]);
}

/// `get` verifies size and digest: bytes changed in storage, or a descriptor whose size does not
/// match, are an integrity failure, never silently returned.
pub fn get_refuses_tampered_or_resized_bytes<F: BlobFixture>(make: &impl Fn() -> F) {
    let fixture = make();
    let store = fixture.store();
    let stored = store.put("pdf", "application/pdf", PDF).expect("put");

    let resized = Artifact { size_bytes: stored.size_bytes + 1, ..stored.clone() };
    assert_kind(
        store.get(&resized),
        |e| matches!(e, CoreError::Integrity(_)),
        "tamanho divergente",
    );

    let mut tampered = PDF.to_vec();
    tampered[0] ^= 0xff;
    fixture.overwrite(&key(&stored, "pdf"), &tampered);
    assert_kind(store.get(&stored), |e| matches!(e, CoreError::Integrity(_)), "bytes adulterados");
}

/// A well-formed descriptor of bytes that were never stored is not found.
pub fn get_of_an_absent_blob_is_not_found<F: BlobFixture>(make: &impl Fn() -> F) {
    let fixture = make();
    let sha256 = sha256_hex(b"nunca gravado");
    let absent = Artifact {
        path: format!("sha256/{sha256}.pdf"),
        sha256,
        media_type: "application/pdf".into(),
        size_bytes: 13,
    };
    assert_kind(fixture.store().get(&absent), |e| matches!(e, CoreError::NotFound(_)), "ausente");
}

/// `put` refuses empty content and extensions outside the allowed set, storing nothing.
pub fn put_refuses_empty_bytes_and_unknown_extensions<F: BlobFixture>(make: &impl Fn() -> F) {
    let fixture = make();
    let store = fixture.store();
    let invalid = |e: &CoreError| matches!(e, CoreError::Invalid(_));
    assert_kind(store.put("pdf", "application/pdf", b""), invalid, "conteúdo vazio");
    assert_kind(
        store.put("exe", "application/octet-stream", PDF),
        invalid,
        "extensão desconhecida",
    );
    assert!(store.list().expect("list").is_empty());
}

/// `remove` deletes one blob, and removing an absent blob is not an error.
pub fn remove_of_an_absent_blob_is_not_an_error<F: BlobFixture>(make: &impl Fn() -> F) {
    let fixture = make();
    let store = fixture.store();
    let pdf = store.put("pdf", "application/pdf", PDF).expect("put PDF");
    let png = store.put("png", "image/png", PNG).expect("put PNG");

    store.remove(&key(&pdf, "pdf")).expect("remover");
    store.remove(&key(&pdf, "pdf")).expect("remover ausente");
    assert_eq!(store.list().expect("list"), [key(&png, "png")]);
    assert_kind(store.get(&pdf), |e| matches!(e, CoreError::NotFound(_)), "removido");
}
