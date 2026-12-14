use super::schema::{
    MIGRATION_V1, MIGRATION_V2, MIGRATION_V3, MIGRATION_V4, MIGRATION_V5, MIGRATION_V6,
    MIGRATION_V7, MIGRATION_V8,
};
use crate::{CoreError, Result};
use rusqlite::{Connection, TransactionBehavior, params};

/// Ordered, immutable schema migrations. A published entry never changes: fixing one means
/// appending another. `schema_migrations` is the single source of the database schema version.
/// Each new migration is pinned by its SHA-256 in `PUBLISHED_MIGRATION_HASHES` (tests below) in
/// the same PR that adds it; `published_migrations_are_immutable` fails while one is missing.
const MIGRATIONS: &[(i64, &str)] = &[
    (1, MIGRATION_V1),
    (2, MIGRATION_V2),
    (3, MIGRATION_V3),
    (4, MIGRATION_V4),
    (5, MIGRATION_V5),
    (6, MIGRATION_V6),
    (7, MIGRATION_V7),
    (8, MIGRATION_V8),
];

/// Latest schema version known by this core build.
pub const SCHEMA_VERSION: i64 = latest_version(MIGRATIONS);

const fn latest_version(migrations: &[(i64, &str)]) -> i64 {
    match migrations.last() {
        Some((version, _)) => *version,
        None => 0,
    }
}

/// Reads the highest applied schema version; `None` when the database has no migration table.
pub fn read_schema_version(conn: &Connection) -> Result<Option<i64>> {
    let has_table: bool = conn.query_row(
        "SELECT EXISTS (
            SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'schema_migrations'
        )",
        [],
        |row| row.get(0),
    )?;
    if !has_table {
        return Ok(None);
    }
    Ok(conn.query_row("SELECT MAX(version) FROM schema_migrations", [], |row| row.get(0))?)
}

/// Refuses a schema version newer than the latest one this core build knows.
pub fn ensure_supported_schema_version(version: Option<i64>) -> Result<()> {
    reject_newer_schema(version, SCHEMA_VERSION)
}

fn reject_newer_schema(version: Option<i64>, latest: i64) -> Result<()> {
    match version {
        Some(found) if found > latest => Err(CoreError::integrity(format!(
            "O banco de dados foi criado por versão mais nova do AIMOB (esquema v{found}; \
             esta versão conhece até a v{latest}). Atualize o AIMOB para abri-lo."
        ))),
        _ => Ok(()),
    }
}

pub(super) fn apply_migrations(conn: &mut Connection) -> Result<()> {
    apply_migration_list(conn, MIGRATIONS)
}

/// Applies, in order and in one `IMMEDIATE` transaction, every migration newer than the recorded
/// version. A newer database is refused before any write; a failing migration rolls back all.
fn apply_migration_list(conn: &mut Connection, migrations: &[(i64, &str)]) -> Result<()> {
    let latest = latest_version(migrations);
    let current = read_schema_version(conn)?;
    reject_newer_schema(current, latest)?;
    if current == Some(latest) {
        return Ok(());
    }

    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    // Re-read under the write lock: another connection may have migrated in between.
    let current = read_schema_version(&tx)?;
    reject_newer_schema(current, latest)?;
    let current = current.unwrap_or(0);
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations (
            version INTEGER PRIMARY KEY,
            applied_at TEXT NOT NULL
        );",
    )?;
    for (version, sql) in migrations.iter().filter(|(version, _)| *version > current) {
        tx.execute_batch(sql)?;
        let now = crate::calendar::now_rfc3339();
        tx.execute(
            "INSERT INTO schema_migrations (version, applied_at) VALUES (?1, ?2)",
            params![version, now],
        )?;
    }
    tx.commit()?;
    Ok(())
}

#[cfg(test)]
mod migration_tests {
    use super::*;

    /// SHA-256 of each published migration's text, checked by `published_migrations_are_immutable`.
    const PUBLISHED_MIGRATION_HASHES: &[(i64, &str)] = &[
        (1, "ed76a96de9c8ea124a64c164bfa0def9fbfe04c5ec3ac1b7a5020b92faeea534"),
        (2, "351a160b8fa8c4be6a1f35ac78483ad4d5241040740020e0dcd843877bb8293a"),
        (3, "3c46572dc8eecf4acabca0486800aa0f4f378ed704c42a56ae2ab432ec786831"),
        (4, "8a511186551cfd7d4f62049c116640a5c84deee5eab2407b7cb8cd9d87326dab"),
        (5, "1bef9f5b85b44815822883bdc9a53e0209a0ac04e9e8c6b3c1cb7bdeef7da9c1"),
        (6, "80f33aeb06de1c6e3d777af0a3b0c229d35c4469f644798a061980e9c38e28e7"),
        (7, "464924292105bdc3087f6d7187c73fff97681deaa98a8c8014e588521e49c7c2"),
        (8, "81637db74420b6273c2072fdb7888d190e6e74ac8827108d32c6cc77d58cc199"),
    ];

    const TEST_V3: &str =
        "ALTER TABLE local_profile ADD COLUMN test_column TEXT NOT NULL DEFAULT 'migrado';";

    fn recorded_versions(conn: &Connection) -> Vec<i64> {
        let mut stmt =
            conn.prepare("SELECT version FROM schema_migrations ORDER BY version").expect("stmt");
        stmt.query_map([], |row| row.get(0))
            .expect("query")
            .collect::<rusqlite::Result<_>>()
            .expect("versions")
    }

    fn table_exists(conn: &Connection, name: &str) -> bool {
        conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1)",
            params![name],
            |row| row.get(0),
        )
        .expect("table lookup")
    }

    #[test]
    fn published_migrations_are_immutable() {
        // Changing a published migration breaks every installed database: append a new one instead.
        let versions: Vec<i64> = MIGRATIONS.iter().map(|(version, _)| *version).collect();
        assert_eq!(versions, (1..=SCHEMA_VERSION).collect::<Vec<_>>());
        let pinned_versions: Vec<i64> =
            PUBLISHED_MIGRATION_HASHES.iter().map(|(version, _)| *version).collect();
        assert_eq!(
            pinned_versions, versions,
            "every migration in MIGRATIONS needs exactly one pin in PUBLISHED_MIGRATION_HASHES"
        );
        for ((version, sql), (_, pinned)) in MIGRATIONS.iter().zip(PUBLISHED_MIGRATION_HASHES) {
            assert_eq!(
                crate::sha256_hex(sql.as_bytes()),
                *pinned,
                "MIGRATION_V{version} changed after publication"
            );
        }
    }

    #[test]
    fn v1_database_is_upgraded_in_order_keeping_its_data() {
        let mut conn = Connection::open_in_memory().expect("conn");
        apply_migration_list(&mut conn, &MIGRATIONS[..1]).expect("v1");
        assert_eq!(read_schema_version(&conn).expect("version"), Some(1));
        conn.execute(
            "INSERT INTO local_profile (id, evaluator_name, updated_at) VALUES ('default', 'Ana', 'x')",
            [],
        )
        .expect("v1 data");

        let upgraded = [MIGRATIONS[0], MIGRATIONS[1], (3, TEST_V3)];
        apply_migration_list(&mut conn, &upgraded).expect("upgrade");

        assert_eq!(recorded_versions(&conn), vec![1, 2, 3]);
        assert!(table_exists(&conn, "import_mapping_profiles"));
        let (name, added): (String, String) = conn
            .query_row("SELECT evaluator_name, test_column FROM local_profile", [], |row| {
                Ok((row.get(0)?, row.get(1)?))
            })
            .expect("migrated row");
        assert_eq!((name.as_str(), added.as_str()), ("Ana", "migrado"));

        // Idempotent: reapplying the same list changes nothing.
        apply_migration_list(&mut conn, &upgraded).expect("reapply");
        assert_eq!(recorded_versions(&conn), vec![1, 2, 3]);
    }

    #[test]
    fn v8_keeps_converted_pdfs_and_accepts_the_engine_renderer() {
        let mut conn = Connection::open_in_memory().expect("conn");
        apply_migration_list(&mut conn, &MIGRATIONS[..7]).expect("v7");
        // Sem o laudo que a linha cita: o que se testa é a tabela, não a chave estrangeira.
        conn.execute_batch("PRAGMA foreign_keys = OFF;").expect("no foreign keys");
        let hash = |c: char| c.to_string().repeat(64);
        conn.execute(
            "INSERT INTO report_pdfs (id, report_id, docx_sha256, pdf_sha256, pdf_size_bytes,
                 converter, converter_version, created_at)
             VALUES ('antigo', 'laudo', ?1, ?2, 10, 'word', '16.0', '2026-01-01T00:00:00Z')",
            params![hash('a'), hash('b')],
        )
        .expect("converted pdf");

        apply_migrations(&mut conn).expect("v8");

        let old: (String, String, i64) = conn
            .query_row(
                "SELECT renderer, renderer_version, pdf_size_bytes FROM report_pdfs
                 WHERE id = 'antigo'",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .expect("converted pdf kept");
        assert_eq!(old, ("word".into(), "16.0".into(), 10));
        let insert = |id: &str, renderer: &str| {
            conn.execute(
                "INSERT INTO report_pdfs (id, report_id, docx_sha256, pdf_sha256, pdf_size_bytes,
                     renderer, renderer_version, created_at)
                 VALUES (?1, 'laudo', ?2, ?3, 10, ?4, '1', '2026-12-13T00:00:00Z')",
                params![id, hash('a'), hash('c'), renderer],
            )
        };
        insert("motor", "aimob-engine").expect("engine renderer accepted");
        insert("outro", "gotenberg").expect_err("unknown renderer refused");
        conn.execute("UPDATE report_pdfs SET renderer_version = 'x' WHERE id = 'motor'", [])
            .expect_err("report pdfs stay immutable");
        let indexed: bool = conn
            .query_row(
                "SELECT EXISTS (SELECT 1 FROM sqlite_master
                 WHERE type = 'index' AND name = 'idx_report_pdfs_report')",
                [],
                |row| row.get(0),
            )
            .expect("index lookup");
        assert!(indexed);
    }

    #[test]
    fn failing_migration_leaves_version_and_tables_untouched() {
        let mut conn = Connection::open_in_memory().expect("conn");
        apply_migrations(&mut conn).expect("current schema");

        // Both broken steps come after the current schema, so the half-done one is really tried.
        let broken = [
            MIGRATIONS,
            &[
                (SCHEMA_VERSION + 1, "CREATE TABLE half_done (x INTEGER);"),
                (SCHEMA_VERSION + 2, "SELECT * FROM missing_table;"),
            ],
        ]
        .concat();
        apply_migration_list(&mut conn, &broken).expect_err("broken migration");

        assert_eq!(read_schema_version(&conn).expect("version"), Some(SCHEMA_VERSION));
        assert!(!table_exists(&conn, "half_done"));
    }

    #[test]
    fn newer_database_is_refused_without_writing() {
        let mut conn = Connection::open_in_memory().expect("conn");
        apply_migrations(&mut conn).expect("current schema");
        conn.execute(
            "INSERT INTO schema_migrations (version, applied_at) VALUES (999, 'futuro')",
            [],
        )
        .expect("future version");
        let schema_cookie = |conn: &Connection| -> i64 {
            conn.query_row("PRAGMA schema_version", [], |row| row.get(0)).expect("cookie")
        };
        let before = (schema_cookie(&conn), conn.total_changes());

        let err = apply_migrations(&mut conn).expect_err("newer schema refused");

        assert!(
            matches!(&err, CoreError::Integrity(msg) if msg.contains("versão mais nova do AIMOB"))
        );
        assert_eq!((schema_cookie(&conn), conn.total_changes()), before);
        assert!(ensure_supported_schema_version(Some(999)).is_err());
        assert!(ensure_supported_schema_version(Some(SCHEMA_VERSION)).is_ok());
        assert!(ensure_supported_schema_version(None).is_ok());
    }
}
