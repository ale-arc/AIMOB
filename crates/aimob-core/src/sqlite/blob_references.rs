//! Which blobs the database still references, read without knowing the schema: every
//! lowercase SHA-256 digest written in any text column of any table counts. A table added
//! later protects its blobs with no change here; digests that are not blobs only keep more.

use crate::Result;
use rusqlite::{Connection, types::ValueRef};
use std::collections::BTreeSet;

const DIGEST_LEN: usize = 64;

pub(super) fn referenced_digests(conn: &Connection) -> Result<BTreeSet<String>> {
    let mut tables = conn.prepare(
        "SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%'",
    )?;
    let tables = tables
        .query_map([], |row| row.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;

    let mut digests = BTreeSet::new();
    for table in tables {
        let mut stmt =
            conn.prepare(&format!("SELECT * FROM \"{}\"", table.replace('"', "\"\"")))?;
        let columns = stmt.column_count();
        let mut rows = stmt.query([])?;
        while let Some(row) = rows.next()? {
            for column in 0..columns {
                if let ValueRef::Text(text) = row.get_ref(column)? {
                    collect_digests(text, &mut digests);
                }
            }
        }
    }
    Ok(digests)
}

/// Adds every 64-character window of each lowercase hex run, so a digest glued to other hex
/// digits still counts as referenced.
fn collect_digests(text: &[u8], digests: &mut BTreeSet<String>) {
    let is_hex = |b: &u8| matches!(b, b'0'..=b'9' | b'a'..=b'f');
    for run in text.split(|b| !is_hex(b)) {
        for window in run.windows(DIGEST_LEN) {
            // The bytes are ASCII hex, so the conversion cannot fail.
            if let Ok(digest) = std::str::from_utf8(window) {
                digests.insert(digest.to_owned());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: &str = "9b5744046b6b39af46805c43a4ee0f9b696eee9d3eca56f6b74f9c9ad5d9c151";
    const B: &str = "0000000000000000000000000000000000000000000000000000000000000001";

    fn digests_in(text: &str) -> BTreeSet<String> {
        let mut digests = BTreeSet::new();
        collect_digests(text.as_bytes(), &mut digests);
        digests
    }

    #[test]
    fn finds_digests_in_json_paths_and_bare_columns() {
        let json = format!(r#"{{"path":"sha256/{A}.png","sha256":"{A}","x":"{B}"}}"#);
        assert_eq!(digests_in(&json), BTreeSet::from([A.to_owned(), B.to_owned()]));
        assert_eq!(digests_in(B), BTreeSet::from([B.to_owned()]));
    }

    #[test]
    fn ignores_short_and_uppercase_runs_but_keeps_digests_inside_longer_runs() {
        assert!(digests_in(&A[1..]).is_empty());
        assert!(digests_in(&A.to_uppercase()).is_empty());
        assert!(digests_in(&format!("f{A}")).contains(A));
    }

    #[test]
    fn reads_every_text_column_of_every_table() {
        let conn = Connection::open_in_memory().expect("sqlite");
        conn.execute_batch(&format!(
            "CREATE TABLE \"tabela nova\" (n INTEGER, nota TEXT, outra TEXT);
             INSERT INTO \"tabela nova\" VALUES (1, NULL, '{A}');
             CREATE TABLE outra (doc TEXT);
             INSERT INTO outra VALUES ('{{\"artifact\":\"sha256/{B}.pdf\"}}');"
        ))
        .expect("schema");

        let digests = referenced_digests(&conn).expect("digests");

        assert_eq!(digests, BTreeSet::from([A.to_owned(), B.to_owned()]));
    }
}
