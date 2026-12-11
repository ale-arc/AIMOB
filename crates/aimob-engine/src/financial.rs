//! Decimal valuation formulas retained from the previous analytical implementation.
//! Values are transported as strings; arithmetic never passes through IEEE-754 money.
//! `decimal` and `income` hold the exact contracts that replace these kernels stage by stage.
pub mod decimal;
pub mod income;

use rust_decimal::{Decimal, RoundingStrategy};
use serde_json::{Value, json};
use std::collections::BTreeMap;

type Result<T> = std::result::Result<T, String>;
fn amount(input: &Value, key: &str) -> Result<Decimal> {
    input[key]
        .as_str()
        .ok_or_else(|| format!("{key} deve ser uma string decimal."))?
        .parse()
        .map_err(|_| format!("Decimal inválido em {key}."))
}
fn optional(input: &Value, key: &str) -> Result<Decimal> {
    if input.get(key).is_none() { Ok(Decimal::ZERO) } else { amount(input, key) }
}
fn rate(input: &Value, key: &str) -> Result<Decimal> {
    let value = amount(input, key)?;
    if value < Decimal::ZERO || value > Decimal::ONE {
        return Err(format!("{key} deve estar entre 0 e 1."));
    }
    Ok(value)
}
fn checked(value: Option<Decimal>) -> Result<Decimal> {
    value.ok_or_else(|| "Operação monetária excedeu a resolução decimal.".into())
}
fn money(value: Decimal) -> String {
    let mut rounded = value.round_dp_with_strategy(2, RoundingStrategy::MidpointAwayFromZero);
    rounded.rescale(2);
    rounded.to_string()
}
fn discount(value: Decimal, rate: Decimal, years: u64) -> Result<Decimal> {
    if rate <= -Decimal::ONE || years == 0 || years > 1000 {
        return Err("Taxa de desconto ou horizonte inválido.".into());
    }
    let base = checked(Decimal::ONE.checked_add(rate))?;
    let mut divisor = Decimal::ONE;
    for _ in 0..years {
        divisor = checked(divisor.checked_mul(base))?;
    }
    checked(value.checked_div(divisor))
}
pub fn execute(method: &str, input: &Value) -> Result<Value> {
    let mut components: BTreeMap<&str, String> = BTreeMap::new();
    let total = match method {
        "cost" => {
            let land = amount(input, "land_value")?;
            let reproduction = amount(input, "reproduction_cost")?;
            let depreciation =
                checked(reproduction.checked_mul(rate(input, "depreciation_rate")?))?;
            let improvements = checked(reproduction.checked_sub(depreciation))?;
            let indirect = optional(input, "indirect_costs")?;
            components.insert("land", money(land));
            components.insert("reproduction_cost", money(reproduction));
            components.insert("depreciation", money(depreciation));
            components.insert("depreciated_improvements", money(improvements));
            components.insert("indirect_costs", money(indirect));
            checked(checked(land.checked_add(improvements))?.checked_add(indirect))?
        }
        "evolutive" => {
            let land = amount(input, "land_value")?;
            let improvements = amount(input, "improvements_value")?;
            let factor = amount(input, "commercialization_factor")?;
            if factor <= Decimal::ZERO {
                return Err("Fator de comercialização deve ser positivo.".into());
            }
            let subtotal = checked(land.checked_add(improvements))?;
            components.insert("land", money(land));
            components.insert("improvements", money(improvements));
            components.insert("subtotal", money(subtotal));
            components.insert("commercialization_factor", factor.to_string());
            checked(subtotal.checked_mul(factor))?
        }
        "direct_income_capitalization" => {
            let gross = amount(input, "monthly_gross_income")?;
            let vacancy = rate(input, "vacancy_rate")?;
            let expenses = amount(input, "monthly_expenses")?;
            let cap = amount(input, "annual_cap_rate")?;
            if cap <= Decimal::ZERO {
                return Err("Taxa de capitalização deve ser positiva.".into());
            }
            let net =
                checked(checked(gross.checked_mul(Decimal::ONE - vacancy))?.checked_sub(expenses))?;
            let annual = checked(net.checked_mul(Decimal::from(12)))?;
            components.insert("net_annual_income", money(annual));
            checked(annual.checked_div(cap))?
        }
        "discounted_cash_flow" => {
            let flows = input["annual_cash_flows"]
                .as_array()
                .filter(|items| !items.is_empty())
                .ok_or("Informe ao menos um fluxo de caixa.")?;
            let rate = amount(input, "annual_discount_rate")?;
            let mut present = Decimal::ZERO;
            for (index, flow) in flows.iter().enumerate() {
                let value: Decimal = flow
                    .as_str()
                    .ok_or("Fluxo de caixa deve ser uma string decimal.")?
                    .parse()
                    .map_err(|_| "Fluxo de caixa inválido.")?;
                let value = discount(value, rate, index as u64 + 1)?;
                present = checked(present.checked_add(value))?;
            }
            let terminal = discount(optional(input, "terminal_value")?, rate, flows.len() as u64)?;
            components.insert("discounted_terminal_value", money(terminal));
            checked(present.checked_add(terminal))?
        }
        "involutive" => {
            let gross = amount(input, "gross_development_value")?;
            let costs = amount(input, "development_costs")?;
            let marketing = amount(input, "marketing_costs")?;
            let profit = checked(gross.checked_mul(rate(input, "developer_profit_rate")?))?;
            let residual = checked(
                checked(checked(gross.checked_sub(costs))?.checked_sub(marketing))?
                    .checked_sub(profit),
            )?;
            let years = input["development_years"]
                .as_u64()
                .ok_or("Horizonte deve ser inteiro positivo.")?;
            components.insert("gross_development_value", money(gross));
            components.insert("development_costs", money(costs));
            components.insert("marketing_costs", money(marketing));
            components.insert("developer_profit", money(profit));
            components.insert("residual_before_discount", money(residual));
            discount(residual, amount(input, "discount_rate")?, years)?
        }
        "servitude_compensation" => {
            let base = checked(
                checked(
                    amount(input, "affected_area")?.checked_mul(amount(input, "unit_land_value")?),
                )?
                .checked_mul(rate(input, "restriction_factor")?),
            )?;
            components.insert("base_loss", money(base));
            checked(base.checked_add(optional(input, "additional_damages")?))?
        }
        _ => return Err("Método financeiro desconhecido.".into()),
    };
    Ok(
        json!({"method":method,"total_value":money(total),"components":components,"normative_status":"requires_professional_review"}),
    )
}
