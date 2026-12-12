//! Capitalização direta da renda líquida estabilizada (R2, `urban-income-capitalization@1.0.0`).
//!
//! A formação da renda foi recuperada de `aimob-privado@85cf6cf5` (`financial/income.rs`) e
//! conferida contra a decisão canônica: a vacância incide sobre o aluguel bruto, a inadimplência
//! sobre o saldo depois da vacância, cada despesa conserva tipo, pagador e incidência, e cada
//! recuperação se vincula a uma só despesa do proprietário já deduzida. A estabilização é uma
//! declaração com fonte própria; nenhum número a infere. A divisão segue `ratio::divide`.
//!
//! O valor e as recusas são independentes: o valor sai mesmo quando a adoção é recusada, e toda
//! recusa aplicável é listada. Catálogo de cenários, adoção e laudo pertencem à R5.
use super::schedule::{self, Precision};
use super::{
    CapitalizationRate, MonetaryBasis, RatePeriod, Regime, Result, SourceEvidence, SourceState,
    invalid, text,
};
use crate::financial::amount::Amount;
use crate::financial::decimal::{self, Contract};
use crate::financial::ratio;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeSet;

/// Máximo de despesas e de recuperações declaradas.
pub const MAX_CHARGES: usize = 1000;

fn protocol() -> Value {
    serde_json::from_str(include_str!(
        "../../../../../protocols/urban-income-capitalization/1.0.0.json"
    ))
    .expect("bundled income capitalization protocol")
}

/// Versão e hash canônico do contrato da capitalização.
pub fn contract() -> Contract {
    Contract {
        version: "1.0.0".into(),
        sha256: crate::canonical::canonical_hash(&protocol())
            .expect("finite income capitalization protocol"),
    }
}

/// Condição de aluguel adotada: contratada ou de mercado.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RentalBasis {
    Market,
    Contract,
}

/// Natureza da despesa. O IR particular do investidor não é uma delas.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ExpenseKind {
    OwnerExpense,
    OperationTax,
    Reinvestment,
}

/// Quem suporta a despesa.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Payer {
    Owner,
    Tenant,
}

/// Despesa mensal declarada, com incidência explícita na renda líquida do proprietário.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Expense {
    pub id: String,
    pub kind: ExpenseKind,
    pub amount: String,
    pub payer: Payer,
    pub included_in_net_income: bool,
    pub source: SourceEvidence,
}

/// Recuperação ou reembolso mensal de uma despesa do proprietário.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Recovery {
    pub id: String,
    pub expense_id: String,
    pub amount: String,
    pub source: SourceEvidence,
}

/// Formação mensal da renda. Listas vazias são declaração explícita; ausência é recusada.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IncomeFormation {
    pub rental_basis: RentalBasis,
    pub gross_monthly_rent: String,
    pub rent_source: SourceEvidence,
    pub vacancy_rate: String,
    pub vacancy_source: SourceEvidence,
    pub default_rate: String,
    pub default_source: SourceEvidence,
    pub expenses: Vec<Expense>,
    pub recoveries: Vec<Recovery>,
}

/// Premissas da capitalização direta declaradas pelo avaliador.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Capitalization {
    pub monetary_basis: MonetaryBasis,
    pub income: IncomeFormation,
    /// Demonstração da condição estabilizada de exploração, com fonte própria.
    pub stabilization: SourceEvidence,
    pub capitalization_rate: CapitalizationRate,
}

/// Linha da formação: o declarado, o que abate a renda, o recuperado e o líquido.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExpenseLine {
    pub id: String,
    pub kind: ExpenseKind,
    pub payer: Payer,
    pub included_in_net_income: bool,
    pub declared: Amount,
    pub deduction: Amount,
    pub recovery: Amount,
    pub net_expense: Amount,
}

/// Formação da renda líquida mensal, passo a passo.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Formation {
    pub rental_basis: RentalBasis,
    pub gross_monthly_rent: Amount,
    pub vacancy_rate: String,
    pub vacancy_loss: Amount,
    pub income_after_vacancy: Amount,
    pub default_rate: String,
    pub default_loss: Amount,
    pub income_after_losses: Amount,
    pub expenses: Vec<ExpenseLine>,
    pub expense_total: Amount,
    pub recovery_total: Amount,
    pub net_monthly_income: Amount,
}

/// Taxa de capitalização como declarada, sem conversão de período nem de regime.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DeclaredRate {
    pub value: String,
    pub period: RatePeriod,
    pub regime: Regime,
}

/// Base temporal: a renda é levada ao período da taxa, nunca a taxa ao período da renda.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TemporalBasis {
    pub rate: DeclaredRate,
    pub months_capitalized: u32,
    pub capitalized_income: Amount,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Sign {
    Positive,
    Zero,
    Negative,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Representation {
    ExactTerminating,
    RoundedDecimal,
}

/// Numerador e denominador originais da divisão, com a política aplicada.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Ratio {
    pub numerator: String,
    pub denominator: String,
    pub policy: String,
}

/// Valor capitalizado. `display2` arredonda o racional original, não a aproximação.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CapitalizedValue {
    pub amount: String,
    pub display2: String,
    pub sign: Sign,
    pub representation: Representation,
    pub absolute_error_bound: String,
    pub ratio: Ratio,
}

/// Motivo pelo qual o valor não pode ser adotado; independente de o valor ter saído.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Refusal {
    /// Contrato, família e caso sem qualificação executável.
    ContractNotQualified,
    /// Estabilização não demonstrada por declaração com fonte.
    StabilizationNotDemonstrated,
    /// Premissa material sem fonte declarada.
    PendingPremises,
    /// Valor zero ou negativo: diagnóstico visível, nunca convertido em zero.
    NonpositiveValue,
}

/// Fonte da estabilização como declarada.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Stabilization {
    pub state: SourceState,
    pub statement: String,
}

/// Capitalização conferida. Não qualifica fontes, família ou caso e não habilita adoção.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Valuation {
    pub contract: Contract,
    pub schedule_contract: Contract,
    pub precision: Precision,
    pub monetary_basis: MonetaryBasis,
    pub formation: Formation,
    pub stabilization: Stabilization,
    pub temporal_basis: TemporalBasis,
    pub value: CapitalizedValue,
    pub pending_premises: Vec<String>,
    pub refusals: Vec<Refusal>,
    pub adoption_eligible: bool,
}

/// Renda capitalizada `numerator / rate` por `ratio::divide`, com numerador e denominador
/// originais. Comum à capitalização direta e à capitalização de saída do residual (R3).
pub(crate) fn capitalized(numerator: Decimal, rate: Decimal) -> Result<CapitalizedValue> {
    let quotient = ratio::divide(numerator, rate)?;
    let sign = if numerator.is_zero() {
        Sign::Zero
    } else if numerator.is_sign_negative() {
        Sign::Negative
    } else {
        Sign::Positive
    };
    Ok(CapitalizedValue {
        amount: quotient.value.to_string(),
        display2: quotient.display,
        sign,
        representation: if quotient.exact {
            Representation::ExactTerminating
        } else {
            Representation::RoundedDecimal
        },
        absolute_error_bound: if quotient.exact { "0" } else { "0.000000005" }.into(),
        ratio: Ratio {
            numerator: numerator.normalize().to_string(),
            denominator: rate.normalize().to_string(),
            policy: ratio::DIVISION_POLICY.into(),
        },
    })
}

fn nonnegative(value: &str, role: &str) -> Result<Decimal> {
    let amount = decimal::parse(value)?;
    if amount < Decimal::ZERO {
        return Err(invalid(&format!("{role} não pode ser negativo; o líquido pode.")));
    }
    Ok(amount)
}

fn loss_rate(value: &str, role: &str) -> Result<Decimal> {
    let rate = decimal::parse(value)?;
    if rate < Decimal::ZERO || rate > Decimal::ONE {
        return Err(invalid(&format!("A taxa de {role} deve estar entre 0 e 1.")));
    }
    Ok(rate)
}

fn identifier(id: &str) -> Result<()> {
    text(id, "Despesas e recuperações exigem identificador não vazio.")
}

impl Capitalization {
    /// Todas as fontes citadas, para que o núcleo confira as evidências do caso.
    pub fn sources(&self) -> impl Iterator<Item = &SourceEvidence> {
        let income = &self.income;
        [
            &income.rent_source,
            &income.vacancy_source,
            &income.default_source,
            &self.stabilization,
            &self.capitalization_rate.0.source,
        ]
        .into_iter()
        .chain(income.expenses.iter().map(|expense| &expense.source))
        .chain(income.recoveries.iter().map(|recovery| &recovery.source))
    }

    fn pending(&self) -> Vec<String> {
        let income = &self.income;
        let named = [
            ("rent", &income.rent_source),
            ("vacancy", &income.vacancy_source),
            ("default", &income.default_source),
            ("stabilization", &self.stabilization),
            ("capitalizationRate", &self.capitalization_rate.0.source),
        ]
        .into_iter()
        .map(|(path, source)| (path.to_string(), source));
        let expenses =
            income.expenses.iter().map(|item| (format!("expense:{}", item.id), &item.source));
        let recoveries =
            income.recoveries.iter().map(|item| (format!("recovery:{}", item.id), &item.source));
        named
            .chain(expenses)
            .chain(recoveries)
            .filter(|(_, source)| source.state == SourceState::Pending)
            .map(|(path, _)| path)
            .collect()
    }

    /// Recupera a recuperação de cada despesa, conferindo vínculo, unicidade e limite.
    fn recoveries(&self) -> Result<Vec<Decimal>> {
        let income = &self.income;
        let mut recovered = vec![None; income.expenses.len()];
        let mut ids = BTreeSet::new();
        for recovery in &income.recoveries {
            identifier(&recovery.id)?;
            recovery.source.validate()?;
            let amount = nonnegative(&recovery.amount, "Recuperação")?;
            let index = income
                .expenses
                .iter()
                .position(|expense| expense.id == recovery.expense_id)
                .ok_or_else(|| {
                    invalid(&format!(
                        "A recuperação {} cita a despesa {}, que não está declarada.",
                        recovery.id, recovery.expense_id
                    ))
                })?;
            let expense = &income.expenses[index];
            if !ids.insert(&recovery.id) || recovered[index].is_some() {
                return Err(invalid(&format!(
                    "A recuperação {} está repetida ou é a segunda da despesa {}.",
                    recovery.id, expense.id
                )));
            }
            if expense.payer != Payer::Owner || !expense.included_in_net_income {
                return Err(invalid(&format!(
                    "A recuperação {} cita a despesa {}, que não abate a renda líquida do \
                     proprietário. Retire a recuperação ou volte a abater a despesa.",
                    recovery.id, expense.id
                )));
            }
            if amount > decimal::parse(&expense.amount)? {
                return Err(invalid(&format!(
                    "A recuperação {} não pode exceder a despesa {}.",
                    recovery.id, expense.id
                )));
            }
            recovered[index] = Some(amount);
        }
        Ok(recovered.into_iter().map(|amount| amount.unwrap_or(Decimal::ZERO)).collect())
    }

    fn form(&self) -> Result<Formation> {
        let income = &self.income;
        if income.expenses.len() > MAX_CHARGES || income.recoveries.len() > MAX_CHARGES {
            return Err(invalid("Declare no máximo 1000 despesas e 1000 recuperações."));
        }
        for source in [&income.rent_source, &income.vacancy_source, &income.default_source] {
            source.validate()?;
        }
        let gross = nonnegative(&income.gross_monthly_rent, "O aluguel bruto")?;
        let vacancy = decimal::mul(gross, loss_rate(&income.vacancy_rate, "vacância")?)?;
        let after_vacancy = decimal::sub(gross, vacancy)?;
        let default =
            decimal::mul(after_vacancy, loss_rate(&income.default_rate, "inadimplência")?)?;
        let after_losses = decimal::sub(after_vacancy, default)?;

        let mut ids = BTreeSet::new();
        for expense in &income.expenses {
            identifier(&expense.id)?;
            expense.source.validate()?;
            nonnegative(&expense.amount, "A despesa")?;
            if !ids.insert(&expense.id) {
                return Err(invalid("Despesa repetida."));
            }
            if expense.payer == Payer::Tenant && expense.included_in_net_income {
                return Err(invalid(
                    "Despesa suportada pelo ocupante não abate a renda líquida do proprietário.",
                ));
            }
        }
        let recoveries = self.recoveries()?;
        let mut lines = Vec::with_capacity(income.expenses.len());
        let mut expense_total = Decimal::ZERO;
        let mut recovery_total = Decimal::ZERO;
        for (expense, recovery) in income.expenses.iter().zip(recoveries) {
            let declared = decimal::parse(&expense.amount)?;
            let deduction = if expense.included_in_net_income { declared } else { Decimal::ZERO };
            expense_total = decimal::add(expense_total, deduction)?;
            recovery_total = decimal::add(recovery_total, recovery)?;
            lines.push(ExpenseLine {
                id: expense.id.clone(),
                kind: expense.kind,
                payer: expense.payer,
                included_in_net_income: expense.included_in_net_income,
                declared: Amount::of(declared)?,
                deduction: Amount::of(deduction)?,
                recovery: Amount::of(recovery)?,
                net_expense: Amount::of(decimal::sub(deduction, recovery)?)?,
            });
        }
        let net = decimal::add(decimal::sub(after_losses, expense_total)?, recovery_total)?;
        Ok(Formation {
            rental_basis: income.rental_basis,
            gross_monthly_rent: Amount::of(gross)?,
            vacancy_rate: income.vacancy_rate.clone(),
            vacancy_loss: Amount::of(vacancy)?,
            income_after_vacancy: Amount::of(after_vacancy)?,
            default_rate: income.default_rate.clone(),
            default_loss: Amount::of(default)?,
            income_after_losses: Amount::of(after_losses)?,
            expenses: lines,
            expense_total: Amount::of(expense_total)?,
            recovery_total: Amount::of(recovery_total)?,
            net_monthly_income: Amount::of(net)?,
        })
    }

    /// Confere as premissas, forma a renda e capitaliza; recusa em vez de arredondar a zero.
    pub fn capitalize(&self) -> Result<Valuation> {
        let basis = &self.monetary_basis;
        basis.base_date()?;
        let rate = self.capitalization_rate.validate(basis)?;
        self.stabilization.validate()?;
        let formation = self.form()?;
        let net = decimal::parse(&formation.net_monthly_income.exact)?;
        let declared = &self.capitalization_rate.0;
        let months: u32 = match declared.period {
            RatePeriod::Annual => 12,
            RatePeriod::Monthly => 1,
        };
        let numerator = decimal::mul(net, Decimal::from(months))?;
        let value = capitalized(numerator, rate)?;
        let pending = self.pending();
        let mut refusals = vec![Refusal::ContractNotQualified];
        if self.stabilization.state == SourceState::Pending {
            refusals.push(Refusal::StabilizationNotDemonstrated);
        }
        if !pending.is_empty() {
            refusals.push(Refusal::PendingPremises);
        }
        if value.sign != Sign::Positive {
            refusals.push(Refusal::NonpositiveValue);
        }
        Ok(Valuation {
            contract: contract(),
            schedule_contract: schedule::contract(),
            precision: Precision::income(),
            monetary_basis: basis.clone(),
            formation,
            stabilization: Stabilization {
                state: self.stabilization.state,
                statement: self.stabilization.statement.clone(),
            },
            temporal_basis: TemporalBasis {
                rate: DeclaredRate {
                    value: declared.value.clone(),
                    period: declared.period,
                    regime: declared.regime,
                },
                months_capitalized: months,
                capitalized_income: Amount::of(numerator)?,
            },
            value,
            pending_premises: pending,
            refusals,
            adoption_eligible: false,
        })
    }
}
