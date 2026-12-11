//! Cronograma mensal da frente de renda (R1, contrato `urban-income-schedule@1.0.0`).
//!
//! O período `0` é o instante da data-base e leva o fluxo inicial, sem desconto. O período
//! `k ≥ 1` termina `k` meses civis depois da data-base (no último dia do mês quando o dia não
//! existe) e leva o fluxo do fim desse mês; seu expoente de desconto é `k` meses. A consolidação
//! anual só soma meses para consulta: não é valor, não desconta e não converte taxas. Valores
//! autoritativos são decimais exatos; a apresentação em duas casas é derivada e nunca os substitui.
use super::{
    CapitalizationRate, DiscountRate, MonetaryBasis, RatePeriod, Regime, Result, SourceEvidence,
    SourceState, invalid,
};
use crate::financial::decimal::{self, Contract};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Horizonte máximo, em meses (100 anos).
pub const MAX_HORIZON_MONTHS: u32 = 1200;
/// Política de divisão que as famílias de renda usam sobre este cronograma.
pub const DIVISION_POLICY: &str = "income-rational-8@1.0.0";

fn protocol() -> Value {
    serde_json::from_str(include_str!("../../../../../protocols/urban-income-schedule/1.0.0.json"))
        .expect("bundled income schedule protocol")
}

/// Versão e hash canônico do contrato do cronograma.
pub fn contract() -> Contract {
    Contract {
        version: "1.0.0".into(),
        sha256: crate::canonical::canonical_hash(&protocol())
            .expect("finite income schedule protocol"),
    }
}

/// Premissas monetárias e cronograma declarados pelo avaliador.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Schedule {
    pub monetary_basis: MonetaryBasis,
    pub horizon_months: u32,
    /// Fluxo do instante da data-base, sem desconto.
    pub initial_flow: String,
    /// Fluxos do fim de cada mês `1..=horizonMonths`, na ordem.
    pub monthly_flows: Vec<String>,
    pub flows_source: SourceEvidence,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub discount_rate: Option<DiscountRate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub capitalization_rate: Option<CapitalizationRate>,
}

/// Natureza do instante de um período.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PeriodKind {
    Initial,
    EndOfMonth,
}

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

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Period {
    pub month: u32,
    pub kind: PeriodKind,
    pub instant: String,
    pub discount_exponent_months: u32,
    pub amount: Amount,
}

/// Soma de consulta de até doze meses consecutivos; o fluxo inicial fica fora.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Year {
    pub year: u32,
    pub first_month: u32,
    pub last_month: u32,
    pub complete: bool,
    pub total: Amount,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Totals {
    pub initial: Amount,
    pub monthly: Amount,
    /// Soma sem desconto de todos os fluxos; não é valor do imóvel.
    pub undiscounted: Amount,
}

/// Taxa conferida, sem conversão de período nem de regime.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CheckedRate {
    pub value: String,
    pub period: RatePeriod,
    pub regime: Regime,
    pub nonpositive: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Rates {
    pub discount: Option<CheckedRate>,
    pub capitalization: Option<CheckedRate>,
}

/// Política de precisão e arredondamento aplicada, declarada no resultado.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Precision {
    pub arithmetic: Contract,
    pub authoritative: String,
    pub display: String,
    pub division_policy: String,
}

impl Precision {
    /// Política comum às famílias de renda: decimal exato, duas casas derivadas, divisão própria.
    pub fn income() -> Self {
        Self {
            arithmetic: decimal::contract(),
            authoritative: "exact_terminating_decimal".into(),
            display: "two_places_midpoint_away_from_zero".into(),
            division_policy: DIVISION_POLICY.into(),
        }
    }
}

/// Cronograma conferido. Não qualifica fontes, família ou caso e não habilita adoção.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Projection {
    pub contract: Contract,
    pub precision: Precision,
    pub monetary_basis: MonetaryBasis,
    pub horizon_months: u32,
    pub periods: Vec<Period>,
    pub years: Vec<Year>,
    pub totals: Totals,
    pub rates: Rates,
    pub pending_premises: Vec<String>,
    pub adoption_eligible: bool,
}

fn leap(year: i32) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        2 if leap(year) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// Data civil `months` meses depois de `(year, month, day)`, no último dia do mês quando o dia
/// não existe nele.
pub fn add_months((year, month, day): (i32, u32, u32), months: u32) -> Result<String> {
    let index = i64::from(year) * 12 + i64::from(month - 1) + i64::from(months);
    let target_year = i32::try_from(index.div_euclid(12))
        .ok()
        .filter(|year| *year <= 9999)
        .ok_or_else(|| invalid("O cronograma ultrapassa o ano 9999."))?;
    let target_month = (index.rem_euclid(12) + 1) as u32;
    let target_day = day.min(days_in_month(target_year, target_month));
    Ok(format!("{target_year:04}-{target_month:02}-{target_day:02}"))
}

fn checked_rate(value: Decimal, period: RatePeriod, regime: Regime) -> CheckedRate {
    CheckedRate { value: value.to_string(), period, regime, nonpositive: value <= Decimal::ZERO }
}

impl Schedule {
    /// Confere as premissas e projeta o cronograma; recusa em vez de arredondar ou imputar zero.
    pub fn project(&self) -> Result<Projection> {
        let basis = &self.monetary_basis;
        let base = basis.base_date()?;
        if self.horizon_months == 0 || self.horizon_months > MAX_HORIZON_MONTHS {
            return Err(invalid("O horizonte do cronograma deve ter de 1 a 1200 meses."));
        }
        if self.monthly_flows.len() != self.horizon_months as usize {
            return Err(invalid(
                "Declare exatamente um fluxo para o fim de cada mês do horizonte.",
            ));
        }
        self.flows_source.validate()?;
        let mut pending = Vec::new();
        if self.flows_source.state == SourceState::Pending {
            pending.push("flows".to_string());
        }
        let discount = match &self.discount_rate {
            Some(rate) => {
                let value = rate.validate(basis)?;
                if rate.source.state == SourceState::Pending {
                    pending.push("discountRate".into());
                }
                Some(checked_rate(value, rate.period, rate.regime))
            }
            None => None,
        };
        let capitalization = match &self.capitalization_rate {
            Some(rate) => {
                let value = rate.validate(basis)?;
                if rate.0.source.state == SourceState::Pending {
                    pending.push("capitalizationRate".into());
                }
                Some(checked_rate(value, rate.0.period, rate.0.regime))
            }
            None => None,
        };

        let initial = decimal::parse(&self.initial_flow)?;
        let mut periods = Vec::with_capacity(self.monthly_flows.len() + 1);
        periods.push(Period {
            month: 0,
            kind: PeriodKind::Initial,
            instant: add_months(base, 0)?,
            discount_exponent_months: 0,
            amount: Amount::of(initial)?,
        });
        let mut monthly_total = Decimal::ZERO;
        let mut years = Vec::new();
        let mut year_total = Decimal::ZERO;
        for (index, flow) in self.monthly_flows.iter().enumerate() {
            let month = index as u32 + 1;
            let value = decimal::parse(flow)?;
            monthly_total = decimal::add(monthly_total, value)?;
            year_total = decimal::add(year_total, value)?;
            periods.push(Period {
                month,
                kind: PeriodKind::EndOfMonth,
                instant: add_months(base, month)?,
                discount_exponent_months: month,
                amount: Amount::of(value)?,
            });
            if month.is_multiple_of(12) || month == self.horizon_months {
                let year = month.div_ceil(12);
                years.push(Year {
                    year,
                    first_month: (year - 1) * 12 + 1,
                    last_month: month,
                    complete: month.is_multiple_of(12),
                    total: Amount::of(year_total)?,
                });
                year_total = Decimal::ZERO;
            }
        }
        Ok(Projection {
            contract: contract(),
            precision: Precision::income(),
            monetary_basis: basis.clone(),
            horizon_months: self.horizon_months,
            periods,
            years,
            totals: Totals {
                initial: Amount::of(initial)?,
                monthly: Amount::of(monthly_total)?,
                undiscounted: Amount::of(decimal::add(initial, monthly_total)?)?,
            },
            rates: Rates { discount, capitalization },
            pending_premises: pending,
            adoption_eligible: false,
        })
    }
}
