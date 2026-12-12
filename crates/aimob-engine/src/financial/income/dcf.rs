//! Fluxo de caixa descontado mensal da renda e valor residual (R3, `urban-income-dcf@1.0.0`).
//!
//! Recuperado de `aimob-privado@85cf6cf5` (`financial/income/dcf.rs`) e conferido contra a
//! decisão canônica e a convenção Q1. Os fluxos, o horizonte e a taxa de desconto constante do
//! cenário são os do cronograma da R1: cada fluxo é descontado pelo expoente
//! `periods[k].discountExponentMonths` da projeção, sem recriar datas, e a taxa conserva o
//! regime real/nominal dos valores. O residual é uma de três alternativas exclusivas, realizada
//! no fim de H com o fator do último fluxo e separada dele: venda com despesas de saída,
//! capitalização da renda líquida dos 12 meses posteriores a H por taxa anual de saída, ou
//! ausência justificada. A renda posterior a H é declarada à parte e nunca repete os fluxos do
//! horizonte. A divisão da capitalização de saída segue `ratio::divide`; o desconto segue a
//! aritmética racional de `dcf_numeric`, porque `(1+i)^k` não cabe no decimal de 96 bits.
//!
//! Diferenças em relação à origem: a formação mensal da renda por período e o catálogo de
//! cenários ficaram fora (o cronograma da R1 já traz o fluxo líquido de cada mês, e catálogo,
//! adoção e natureza econômica são da R5); o envelope de execução do servidor também saiu.
use super::capitalization::{CapitalizedValue, DeclaredRate, capitalized};
use super::dcf_numeric::{self as numeric, Discounter, Fraction, Interval, Kind, MonthlyGrowth};
use super::schedule::{self, PeriodKind, Precision, Projection, Schedule};
use super::{
    CapitalizationRate, DiscountRate, MonetaryBasis, RatePeriod, Result, SourceEvidence,
    SourceState, invalid, text,
};
use crate::financial::amount::Amount;
use crate::financial::decimal::{self, Contract};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeSet;

pub use super::dcf_numeric::{Published, Representation, Sign};

/// Máximo de despesas de saída declaradas na venda residual.
pub const MAX_EXIT_EXPENSES: usize = 1000;
/// Meses de renda posteriores ao horizonte que a capitalização de saída exige.
pub const POST_HORIZON_MONTHS: u32 = 12;
/// Política racional do desconto.
pub const RATIONAL_POLICY: &str = "income-monthly-rational-dcf@1.0.0";

fn protocol() -> Value {
    serde_json::from_str(include_str!("../../../../../protocols/urban-income-dcf/1.0.0.json"))
        .expect("bundled income DCF protocol")
}

/// Versão e hash canônico do contrato do DCF.
pub fn contract() -> Contract {
    Contract {
        version: "1.0.0".into(),
        sha256: crate::canonical::canonical_hash(&protocol()).expect("finite income DCF protocol"),
    }
}

/// Despesa de saída da venda residual, discriminada e com fonte.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExitExpense {
    pub id: String,
    pub amount: String,
    pub source: SourceEvidence,
}

/// Alternativa de encerramento do horizonte. Exatamente uma; nenhuma é presumida.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(
    tag = "kind",
    rename_all = "snake_case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum Residual {
    /// Venda no fim de H, pelo preço fundamentado menos as despesas de saída.
    Sale { gross_sale_price: String, sale_source: SourceEvidence, exit_expenses: Vec<ExitExpense> },
    /// Renda líquida dos 12 meses posteriores a H, capitalizada pela taxa anual de saída.
    PostHorizonCapitalization {
        monthly_net_income: Vec<String>,
        income_source: SourceEvidence,
        stabilization: SourceEvidence,
        exit_capitalization_rate: CapitalizationRate,
    },
    /// Ausência de residual, com justificativa expressa; não é zero presumido.
    NoneJustified { justification: SourceEvidence },
}

/// Premissas próprias do DCF. Fluxos, horizonte e taxa de desconto vêm do cronograma.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Dcf {
    pub residual: Residual,
}

/// Conversão da taxa: exata (taxa mensal ou raiz exata) ou cercada pela raiz duodécima.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Conversion {
    ExactRational,
    AlgebraicRootBracket,
}

/// Taxa de desconto como declarada e suas equivalentes efetivas mensal e anual.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DiscountRateView {
    pub declared: DeclaredRate,
    pub nonpositive: bool,
    pub effective_monthly: Published,
    pub effective_annual: Published,
    pub conversion: Conversion,
    pub root_scale: u32,
}

/// Período descontado: o fluxo do cronograma, seu fator e seu valor presente.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Line {
    pub month: u32,
    pub kind: PeriodKind,
    pub instant: String,
    pub discount_exponent_months: u32,
    pub cash_flow: Amount,
    pub discount_factor: Published,
    pub present_value: Published,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExitExpenseLine {
    pub id: String,
    pub amount: Amount,
}

/// Formação do residual antes do desconto.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(
    tag = "kind",
    rename_all = "snake_case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum ResidualFormation {
    Sale {
        gross_sale_price: Amount,
        exit_expenses: Vec<ExitExpenseLine>,
        exit_expense_total: Amount,
        net_sale: Amount,
    },
    PostHorizonCapitalization {
        first_month: u32,
        last_month: u32,
        monthly_net_income: Vec<Amount>,
        annual_net_income: Amount,
        exit_capitalization_rate: DeclaredRate,
        capitalized: CapitalizedValue,
    },
    NoneJustified {
        statement: String,
    },
}

/// Residual realizado no fim de H, com o fator do último fluxo e separado dele.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ResidualLine {
    pub month: u32,
    pub instant: String,
    pub discount_exponent_months: u32,
    pub formation: ResidualFormation,
    pub discount_factor: Published,
    pub present_value: Published,
}

/// Reconciliação: o total sai dos racionais originais; a soma das linhas apresentadas pode
/// diferir dele por arredondamento, e a diferença é declarada.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Reconciliation {
    pub flows_present_value: Published,
    pub residual_present_value: Published,
    pub sum_of_displayed_lines: String,
    pub display_rounding_adjustment: String,
}

/// Política numérica do DCF, sobre a política comum da renda.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DcfPrecision {
    pub income: Precision,
    pub rational: String,
    pub root_scale: u32,
    pub max_intermediate_bits: u64,
}

/// Motivo pelo qual o valor não pode ser adotado; independente de o valor ter saído.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Refusal {
    /// Contrato, família e caso sem qualificação executável.
    ContractNotQualified,
    /// Premissa material sem fonte declarada.
    PendingPremises,
    /// Desconto zero ou negativo: exige qualificação específica, inexistente aqui.
    NonpositiveDiscountRate,
    /// Capitalização de saída sem estabilização demonstrada.
    StabilizationNotDemonstrated,
    /// Valor zero ou negativo: diagnóstico visível, nunca convertido em zero.
    NonpositiveValue,
}

/// DCF conferido. Não qualifica fontes, família ou caso e não habilita adoção.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Valuation {
    pub contract: Contract,
    pub schedule_contract: Contract,
    pub precision: DcfPrecision,
    pub monetary_basis: MonetaryBasis,
    pub horizon_months: u32,
    pub discount_rate: DiscountRateView,
    pub periods: Vec<Line>,
    pub residual: ResidualLine,
    pub reconciliation: Reconciliation,
    pub value: Published,
    pub pending_premises: Vec<String>,
    pub refusals: Vec<Refusal>,
    pub adoption_eligible: bool,
}

fn nonnegative(value: &str, role: &str) -> Result<Decimal> {
    let amount = decimal::parse(value)?;
    if amount < Decimal::ZERO {
        return Err(invalid(&format!("{role} não pode ser negativo.")));
    }
    Ok(amount)
}

impl Residual {
    /// Fontes citadas pelo residual, para que o núcleo confira as evidências do caso.
    pub fn sources(&self) -> Vec<&SourceEvidence> {
        match self {
            Self::Sale { sale_source, exit_expenses, .. } => std::iter::once(sale_source)
                .chain(exit_expenses.iter().map(|expense| &expense.source))
                .collect(),
            Self::PostHorizonCapitalization {
                income_source,
                stabilization,
                exit_capitalization_rate,
                ..
            } => vec![income_source, stabilization, &exit_capitalization_rate.0.source],
            Self::NoneJustified { justification } => vec![justification],
        }
    }

    fn pending(&self) -> Vec<String> {
        let named: Vec<(String, &SourceEvidence)> = match self {
            Self::Sale { sale_source, exit_expenses, .. } => {
                std::iter::once(("residual:sale".to_string(), sale_source))
                    .chain(exit_expenses.iter().map(|expense| {
                        (format!("residual:exitExpense:{}", expense.id), &expense.source)
                    }))
                    .collect()
            }
            Self::PostHorizonCapitalization {
                income_source,
                stabilization,
                exit_capitalization_rate,
                ..
            } => vec![
                ("residual:income".into(), income_source),
                ("residual:stabilization".into(), stabilization),
                ("residual:exitCapitalizationRate".into(), &exit_capitalization_rate.0.source),
            ],
            Self::NoneJustified { justification } => {
                vec![("residual:justification".into(), justification)]
            }
        };
        named
            .into_iter()
            .filter(|(_, source)| source.state == SourceState::Pending)
            .map(|(path, _)| path)
            .collect()
    }

    /// Confere o residual e devolve sua formação e seu valor exato antes do desconto.
    fn form(&self, basis: &MonetaryBasis, horizon: u32) -> Result<(ResidualFormation, Fraction)> {
        for source in self.sources() {
            source.validate()?;
        }
        match self {
            Self::Sale { gross_sale_price, exit_expenses, .. } => {
                sale(nonnegative(gross_sale_price, "O preço de venda")?, exit_expenses)
            }
            Self::PostHorizonCapitalization {
                monthly_net_income,
                exit_capitalization_rate,
                ..
            } => post_horizon(monthly_net_income, exit_capitalization_rate, basis, horizon),
            Self::NoneJustified { justification } => Ok(none_justified(justification)),
        }
    }
}

/// Venda residual: preço bruto menos as despesas de saída discriminadas, com o sinal preservado.
/// Comum ao DCF (preço declarado) e ao involutivo (estoque remanescente aos preços do projeto).
pub(super) fn sale(
    gross: Decimal,
    exit_expenses: &[ExitExpense],
) -> Result<(ResidualFormation, Fraction)> {
    if exit_expenses.len() > MAX_EXIT_EXPENSES {
        return Err(invalid("Declare no máximo 1000 despesas de saída."));
    }
    let mut ids = BTreeSet::new();
    let mut total = Decimal::ZERO;
    let mut lines = Vec::with_capacity(exit_expenses.len());
    for expense in exit_expenses {
        text(&expense.id, "Despesas de saída exigem identificador não vazio.")?;
        if !ids.insert(&expense.id) {
            return Err(invalid("Despesa de saída repetida."));
        }
        let amount = nonnegative(&expense.amount, "A despesa de saída")?;
        total = decimal::add(total, amount)?;
        lines.push(ExitExpenseLine { id: expense.id.clone(), amount: Amount::of(amount)? });
    }
    let net = decimal::sub(gross, total)?;
    Ok((
        ResidualFormation::Sale {
            gross_sale_price: Amount::of(gross)?,
            exit_expenses: lines,
            exit_expense_total: Amount::of(total)?,
            net_sale: Amount::of(net)?,
        },
        Fraction::decimal(net),
    ))
}

/// Capitalização da renda líquida dos 12 meses posteriores a H pela taxa anual de saída.
pub(super) fn post_horizon(
    monthly_net_income: &[String],
    exit_capitalization_rate: &CapitalizationRate,
    basis: &MonetaryBasis,
    horizon: u32,
) -> Result<(ResidualFormation, Fraction)> {
    if monthly_net_income.len() != POST_HORIZON_MONTHS as usize {
        return Err(invalid(
            "A capitalização de saída exige a renda líquida dos 12 meses posteriores a H.",
        ));
    }
    let rate = exit_capitalization_rate.validate(basis)?;
    let declared = &exit_capitalization_rate.0;
    if declared.period != RatePeriod::Annual {
        return Err(invalid("A taxa de capitalização de saída é anual."));
    }
    let mut annual = Decimal::ZERO;
    let mut months = Vec::with_capacity(monthly_net_income.len());
    for income in monthly_net_income {
        let value = decimal::parse(income)?;
        annual = decimal::add(annual, value)?;
        months.push(Amount::of(value)?);
    }
    let value = Fraction::decimal(annual).div(&Fraction::decimal(rate))?;
    Ok((
        ResidualFormation::PostHorizonCapitalization {
            first_month: horizon + 1,
            last_month: horizon + POST_HORIZON_MONTHS,
            monthly_net_income: months,
            annual_net_income: Amount::of(annual)?,
            exit_capitalization_rate: DeclaredRate {
                value: declared.value.clone(),
                period: declared.period,
                regime: declared.regime,
            },
            capitalized: capitalized(annual, rate)?,
        },
        value,
    ))
}

/// Ausência de residual expressamente justificada; o zero é a ausência declarada.
pub(super) fn none_justified(justification: &SourceEvidence) -> (ResidualFormation, Fraction) {
    (
        ResidualFormation::NoneJustified { statement: justification.statement.clone() },
        Fraction::zero(),
    )
}

/// Confere a taxa de desconto no regime dos valores e a leva ao crescimento mensal equivalente.
pub(super) fn monthly_growth(
    rate: &DiscountRate,
    basis: &MonetaryBasis,
) -> Result<(Decimal, MonthlyGrowth)> {
    let declared = rate.validate(basis)?;
    let growth = match rate.period {
        RatePeriod::Monthly => MonthlyGrowth::monthly(declared)?,
        RatePeriod::Annual => MonthlyGrowth::annual(declared)?,
    };
    Ok((declared, growth))
}

impl DcfPrecision {
    /// Política numérica do desconto mensal racional.
    pub fn current() -> Self {
        Self {
            income: Precision::income(),
            rational: RATIONAL_POLICY.into(),
            root_scale: numeric::ROOT_SCALE,
            max_intermediate_bits: numeric::MAX_BITS,
        }
    }
}

pub(super) fn display_sum(mut lines: impl Iterator<Item = Option<String>>) -> Result<Decimal> {
    lines.try_fold(Decimal::ZERO, |sum, display| {
        let display = display.ok_or_else(|| invalid("Linha monetária sem apresentação."))?;
        decimal::add(sum, decimal::parse(&display)?)
    })
}

/// O que o DCF confere antes de descontar: as premissas já lidas e conferidas.
struct CheckedPremises<'a> {
    projection: Projection,
    rate: &'a DiscountRate,
    declared: Decimal,
    growth: MonthlyGrowth,
    discount_rate: DiscountRateView,
    formation: ResidualFormation,
    residual_value: Fraction,
}

impl Dcf {
    /// Fontes citadas pelas premissas próprias do DCF.
    pub fn sources(&self) -> Vec<&SourceEvidence> {
        self.residual.sources()
    }

    /// Confere o cronograma, a taxa e o residual sem descontar nenhum fluxo. As recusas que
    /// dependem de um fator ou valor presente só aparecem em [`Dcf::value`].
    pub fn check(&self, schedule: &Schedule) -> Result<()> {
        self.checked_premises(schedule).map(|_| ())
    }

    fn checked_premises<'a>(&self, schedule: &'a Schedule) -> Result<CheckedPremises<'a>> {
        let projection = schedule.project()?;
        let basis = &schedule.monetary_basis;
        let rate = schedule
            .discount_rate
            .as_ref()
            .ok_or_else(|| invalid("O DCF exige a taxa de desconto do cronograma."))?;
        let (declared, growth) = monthly_growth(rate, basis)?;
        let discount_rate = DiscountRateView::of(rate, declared, &growth)?;
        let (formation, residual_value) = self.residual.form(basis, projection.horizon_months)?;
        Ok(CheckedPremises {
            projection,
            rate,
            declared,
            growth,
            discount_rate,
            formation,
            residual_value,
        })
    }

    /// Desconta o cronograma e o residual; recusa em vez de arredondar a zero ou converter.
    pub fn value(&self, schedule: &Schedule) -> Result<Valuation> {
        let CheckedPremises {
            projection,
            rate,
            declared,
            growth,
            discount_rate,
            formation,
            residual_value,
        } = self.checked_premises(schedule)?;
        let mut discounter = Discounter::new(&growth);
        let mut periods = Vec::with_capacity(projection.periods.len());
        for period in &projection.periods {
            let cash = decimal::parse(&period.amount.exact)?;
            let line = discounter.discount(period.discount_exponent_months, cash)?;
            periods.push(Line {
                month: period.month,
                kind: period.kind,
                instant: period.instant.clone(),
                discount_exponent_months: period.discount_exponent_months,
                cash_flow: period.amount.clone(),
                discount_factor: numeric::publish(&line.factor, Kind::Factor)?,
                present_value: numeric::publish(&line.present_value, Kind::Money)?,
            });
        }
        let last = projection.periods.last().ok_or_else(|| invalid("Cronograma sem períodos."))?;
        let residual = discounter.at_last(&residual_value)?;
        let flows = discounter.total()?;
        let total = flows.add(&residual.present_value)?;
        let value = numeric::publish(&total, Kind::Money)?;
        let residual = ResidualLine {
            month: last.month,
            instant: last.instant.clone(),
            discount_exponent_months: last.discount_exponent_months,
            formation,
            discount_factor: numeric::publish(&residual.factor, Kind::Factor)?,
            present_value: numeric::publish(&residual.present_value, Kind::Money)?,
        };
        let displayed = display_sum(
            periods
                .iter()
                .map(|line| line.present_value.display2.clone())
                .chain(std::iter::once(residual.present_value.display2.clone())),
        )?;
        let total_display = decimal::parse(value.display2.as_deref().unwrap_or("0"))?;
        let reconciliation = Reconciliation {
            flows_present_value: numeric::publish(&flows, Kind::Money)?,
            residual_present_value: residual.present_value.clone(),
            sum_of_displayed_lines: decimal::money2(displayed)?,
            display_rounding_adjustment: decimal::money2(decimal::sub(total_display, displayed)?)?,
        };

        let mut pending = projection.pending_premises.clone();
        if rate.nonpositive_justification.as_ref().is_some_and(|j| j.state == SourceState::Pending)
        {
            pending.push("discountRateJustification".into());
        }
        pending.extend(self.residual.pending());
        let mut refusals = vec![Refusal::ContractNotQualified];
        if !pending.is_empty() {
            refusals.push(Refusal::PendingPremises);
        }
        if declared <= Decimal::ZERO {
            refusals.push(Refusal::NonpositiveDiscountRate);
        }
        if let Residual::PostHorizonCapitalization { stabilization, .. } = &self.residual
            && stabilization.state == SourceState::Pending
        {
            refusals.push(Refusal::StabilizationNotDemonstrated);
        }
        if value.sign != Sign::Positive {
            refusals.push(Refusal::NonpositiveValue);
        }
        Ok(Valuation {
            contract: contract(),
            schedule_contract: schedule::contract(),
            precision: DcfPrecision::current(),
            monetary_basis: projection.monetary_basis,
            horizon_months: projection.horizon_months,
            discount_rate,
            periods,
            residual,
            reconciliation,
            value,
            pending_premises: pending,
            refusals,
            adoption_eligible: false,
        })
    }
}

impl DiscountRateView {
    /// A taxa como declarada e suas equivalentes efetivas mensal e anual.
    pub(super) fn of(
        rate: &DiscountRate,
        declared: Decimal,
        growth: &MonthlyGrowth,
    ) -> Result<Self> {
        let effective = |interval: Interval| numeric::publish(&interval, Kind::Rate);
        Ok(Self {
            declared: DeclaredRate {
                value: rate.value.clone(),
                period: rate.period,
                regime: rate.regime,
            },
            nonpositive: declared <= Decimal::ZERO,
            effective_monthly: effective(growth.monthly_rate()?)?,
            effective_annual: effective(growth.annual_rate()?)?,
            conversion: if growth.exact {
                Conversion::ExactRational
            } else {
                Conversion::AlgebraicRootBracket
            },
            root_scale: if growth.exact { 0 } else { numeric::ROOT_SCALE },
        })
    }
}
