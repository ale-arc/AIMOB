//! Pins the hex formatting of SHA-256 digests to the FIPS 180-2 vectors, so a change of the
//! `sha2` crate cannot alter the hashes stored in records, blobs and backups.
use aimob_engine::canonical::{hex, sha256_hex};
use sha2::{Digest, Sha256};

const ABC: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
const EMPTY: &str = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";

#[test]
fn sha256_hex_matches_the_standard_vectors() {
    assert_eq!(sha256_hex(b"abc"), ABC);
    assert_eq!(sha256_hex(b""), EMPTY);
}

#[test]
fn hex_of_an_incremental_digest_matches_the_one_shot_hash() {
    let mut hasher = Sha256::new();
    hasher.update(b"a");
    hasher.update(b"bc");
    assert_eq!(hex(&hasher.finalize()), ABC);
}
