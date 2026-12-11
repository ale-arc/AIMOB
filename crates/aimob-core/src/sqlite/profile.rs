//! Queries for the single local evaluator profile.

use crate::{Result, models::LocalProfile};
use rusqlite::{Connection, OptionalExtension, params};

pub(super) fn get_local_profile(conn: &Connection) -> Result<LocalProfile> {
    let row = conn
        .query_row(
            "SELECT evaluator_name, professional_registration, office_name, city, updated_at
                 FROM local_profile WHERE id = 'default'",
            [],
            |row| {
                Ok(LocalProfile {
                    evaluator_name: row.get(0)?,
                    professional_registration: row.get(1)?,
                    office_name: row.get(2)?,
                    city: row.get(3)?,
                    updated_at: row.get(4)?,
                })
            },
        )
        .optional()?;
    Ok(row.unwrap_or(LocalProfile {
        evaluator_name: String::new(),
        professional_registration: String::new(),
        office_name: String::new(),
        city: String::new(),
        updated_at: String::new(),
    }))
}

pub(super) fn save_local_profile(
    conn: &Connection,
    profile: &LocalProfile,
) -> Result<LocalProfile> {
    conn.execute(
        "INSERT INTO local_profile (id, evaluator_name, professional_registration, office_name, city, updated_at)
             VALUES ('default', ?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(id) DO UPDATE SET
               evaluator_name = excluded.evaluator_name,
               professional_registration = excluded.professional_registration,
               office_name = excluded.office_name,
               city = excluded.city,
               updated_at = excluded.updated_at",
        params![
            profile.evaluator_name,
            profile.professional_registration,
            profile.office_name,
            profile.city,
            profile.updated_at,
        ],
    )?;
    Ok(profile.clone())
}
