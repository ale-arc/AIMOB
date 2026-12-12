//! Valor monetário comum às frentes financeiras (renda e custo).
use super::decimal::{self, Result};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

/// Valor exato com a apresentação monetária em duas casas derivada dele.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Amount {
    pub exact: String,
    pub display2: String,
}

impl Amount {
    pub(crate) fn of(value: Decimal) -> Result<Self> {
        Ok(Self { exact: value.to_string(), display2: decimal::money2(value)? })
    }
}
