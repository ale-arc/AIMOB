//! Perfil local do avaliador e do escritório.

use super::*;

const MAX_PROFILE_FIELD_CHARS: usize = 200;

impl<S: AppraisalStore, B: BlobStore> AppraisalService<S, B> {
    /// Returns the local evaluator/office profile used for report authoring.
    pub fn get_local_profile(&self) -> Result<LocalProfile> {
        self.store.get_local_profile()
    }

    /// Validates and saves the local evaluator/office profile.
    pub fn save_local_profile(&self, input: LocalProfileInput) -> Result<LocalProfile> {
        let profile = LocalProfile {
            evaluator_name: validate_profile_field("nome do avaliador", &input.evaluator_name)?,
            professional_registration: validate_profile_field(
                "registro profissional",
                &input.professional_registration,
            )?,
            office_name: validate_profile_field("escritório", &input.office_name)?,
            city: validate_profile_field("cidade", &input.city)?,
            updated_at: crate::calendar::now_rfc3339(),
        };
        self.store.save_local_profile(&profile)
    }
}

fn validate_profile_field(label: &str, raw: &str) -> Result<String> {
    let trimmed = raw.trim();
    if trimmed.chars().count() > MAX_PROFILE_FIELD_CHARS {
        return Err(CoreError::invalid(format!(
            "O campo {label} excede o limite de {MAX_PROFILE_FIELD_CHARS} caracteres."
        )));
    }
    Ok(trimmed.to_string())
}
