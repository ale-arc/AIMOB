//! Canonical JSON and SHA-256 identities for new AIMOB records.
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::fmt::Write;

pub const PROTOCOL_VERSION: &str = "1.0.0";
pub const CANONICALIZATION: &str = "utf8-ordinal-json-v1";
pub const TOLERANCE_FORMULA: &str = "absolute_error <= max(absolute_tolerance, relative_tolerance * max(abs(expected), abs(actual)))";

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum CanonicalizationError {
    UnsupportedNonFiniteNumber,
    SerializationFailure,
}

impl std::fmt::Display for CanonicalizationError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnsupportedNonFiniteNumber => {
                formatter.write_str("canonical JSON accepts only finite numbers")
            }
            Self::SerializationFailure => {
                formatter.write_str("canonical JSON serialization failed")
            }
        }
    }
}

impl std::error::Error for CanonicalizationError {}

/// Serializes JSON with recursively UTF-8-ordinal object keys and stable array order.
pub fn canonical_json(value: &Value) -> Result<String, CanonicalizationError> {
    let mut output = String::new();
    write_canonical_json(value, &mut output)?;
    Ok(output)
}

fn write_canonical_json(value: &Value, output: &mut String) -> Result<(), CanonicalizationError> {
    match value {
        Value::Null => output.push_str("null"),
        Value::Bool(value) => output.push_str(if *value { "true" } else { "false" }),
        Value::Number(value) => {
            if let Some(float) = value.as_f64()
                && !float.is_finite()
            {
                return Err(CanonicalizationError::UnsupportedNonFiniteNumber);
            }
            output.push_str(&value.to_string());
        }
        Value::String(value) => {
            output.push_str(
                &serde_json::to_string(value)
                    .map_err(|_| CanonicalizationError::SerializationFailure)?,
            );
        }
        Value::Array(values) => {
            output.push('[');
            for (index, value) in values.iter().enumerate() {
                if index > 0 {
                    output.push(',');
                }
                write_canonical_json(value, output)?;
            }
            output.push(']');
        }
        Value::Object(values) => {
            let mut entries: Vec<_> = values.iter().collect();
            entries.sort_by(|(left, _), (right, _)| left.as_bytes().cmp(right.as_bytes()));
            output.push('{');
            for (index, (key, value)) in entries.into_iter().enumerate() {
                if index > 0 {
                    output.push(',');
                }
                output.push_str(
                    &serde_json::to_string(key)
                        .map_err(|_| CanonicalizationError::SerializationFailure)?,
                );
                output.push(':');
                write_canonical_json(value, output)?;
            }
            output.push('}');
        }
    }
    Ok(())
}

/// Hashes canonical instance bytes. Schema file hashes use a separate raw-byte family.
pub fn canonical_hash(value: &Value) -> Result<String, CanonicalizationError> {
    let canonical = canonical_json(value)?;
    Ok(sha256_hex(canonical.as_bytes()))
}

/// Lowercase hexadecimal SHA-256 of raw bytes: the one formatting of every AIMOB digest.
pub fn sha256_hex(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

/// Lowercase hexadecimal of a finished digest, for hashers fed incrementally.
pub fn hex(digest: &[u8]) -> String {
    let mut out = String::with_capacity(digest.len() * 2);
    for byte in digest {
        // Writing to a `String` cannot fail.
        let _ = write!(out, "{byte:02x}");
    }
    out
}
