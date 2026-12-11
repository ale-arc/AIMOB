//! Memorized column mappings: local user data on the machine (ADR 0042), never sent anywhere.
//!
//! A profile is identified by the signature of the sheet headers, in order, so the same
//! spreadsheet layout gets its confirmed mapping back in any case. A profile only becomes a
//! suggestion: the appraiser confirms it again before any preview.
use crate::{
    sample_import::{ColumnMapping, StateEncoding},
    sha256_hex,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MappingProfile {
    pub signature: String,
    pub headers: Vec<String>,
    pub columns: Vec<ColumnMapping>,
    pub state_encoding: StateEncoding,
    pub updated_at: String,
}

/// SHA-256 of the normalized headers in order: trimmed, inner spaces collapsed, lower case.
pub fn signature(headers: &[String]) -> String {
    let normalized: Vec<String> = headers
        .iter()
        .map(|header| header.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase())
        .collect();
    sha256_hex(&serde_json::to_vec(&normalized).unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::signature;

    #[test]
    fn signature_ignores_case_and_spacing_but_not_order() {
        let headers =
            |items: &[&str]| items.iter().map(|item| item.to_string()).collect::<Vec<_>>();
        let base = signature(&headers(&["Dado", "Área  Total", "Valor"]));
        assert_eq!(base, signature(&headers(&[" dado", "área total ", "VALOR"])));
        assert_ne!(base, signature(&headers(&["Área Total", "Dado", "Valor"])));
        assert_eq!(base.len(), 64);
    }
}
