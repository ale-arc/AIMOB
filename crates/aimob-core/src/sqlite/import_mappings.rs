//! Queries for memorized import mappings (#718).

use crate::{CoreError, Result, import_mappings::MappingProfile};
use rusqlite::{Connection, OptionalExtension, params};

pub(super) fn find_import_mapping(
    conn: &Connection,
    signature: &str,
) -> Result<Option<MappingProfile>> {
    let raw: Option<String> = conn
        .query_row(
            "SELECT profile FROM import_mapping_profiles WHERE signature = ?1",
            params![signature],
            |row| row.get(0),
        )
        .optional()?;
    raw.map(|raw| serde_json::from_str(&raw).map_err(CoreError::from)).transpose()
}

pub(super) fn save_import_mapping(conn: &Connection, profile: &MappingProfile) -> Result<()> {
    conn.execute(
        "INSERT INTO import_mapping_profiles (signature, profile, updated_at)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(signature) DO UPDATE SET
               profile = excluded.profile,
               updated_at = excluded.updated_at",
        params![profile.signature, serde_json::to_string(profile)?, profile.updated_at],
    )?;
    Ok(())
}

pub(super) fn delete_import_mapping(conn: &Connection, signature: &str) -> Result<()> {
    conn.execute("DELETE FROM import_mapping_profiles WHERE signature = ?1", params![signature])?;
    Ok(())
}
