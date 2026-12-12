//! Método involutivo com aquisição linear do terreno (R4, `urban-involutive@1.0.0`).
//!
//! Recuperado de `aimob-privado@85cf6cf5` (`financial/income/involutive.rs`) e conferido contra a
//! decisão canônica e a convenção Q2. O aproveitamento hipotético declara produtos com estoque e
//! preço, orçamentos próprios do projeto com coberturas disjuntas, a absorção (vendas) e os
//! desembolsos mês a mês. O fluxo líquido de cada mês `0..=H` é descontado como no DCF (R3): mês
//! `0` sem desconto, demais no fim do mês, taxa constante no regime dos valores. O residual é
//! exclusivo e realizado em H com o fator do último fluxo: venda do estoque remanescente menos
//! despesas de saída, capitalização da renda dos 12 meses posteriores a H sobre exatamente o
//! estoque mantido, ou ausência justificada.
//!
//! O terreno é a incógnita `V0`. `P` é o valor presente do desenvolvimento e do residual, sem
//! preço conhecido do terreno e sem os encargos proporcionais a ele; cada encargo declara apenas
//! `αt·V0` no mês `t`. A equação linear `V0 = P / (1 + Σ αt·DFt)` tem denominador certificadamente
//! positivo e solução única, e a memória reconcilia `V0 + VP(encargos) = P`. O projeto não tem
//! financiamento específico, e a remuneração do empreendedor está na taxa de desconto: não há
//! categoria de orçamento para terreno, financiamento ou lucro, e nada a deduz de novo. Resultado
//! zero ou negativo fica visível e recusa adoção; nunca vira zero.
//!
//! Diferenças em relação à origem: catálogo de cenários, natureza econômica, adoção e envelope de
//! execução do servidor são da R5 (#46); vendas e desembolsos são listas com o mês, em vez de um
//! cronograma com uma entrada por mês; as fontes citam evidências do caso, conferidas no núcleo.
use super::dcf::{
    self, DcfPrecision, DiscountRateView, ExitExpense, Refusal, ResidualFormation, ResidualLine,
};
use super::dcf_numeric::{
    self as numeric, Discounter, Fraction, Interval, Kind, MonthlyGrowth, Published, Sign,
};
use super::schedule::{self, PeriodKind};
use super::{
    CapitalizationRate, DiscountRate, MonetaryBasis, Result, SourceEvidence, SourceState, invalid,
    text,
};
use crate::financial::amount::Amount;
use crate::financial::decimal::{self, Contract};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// Máximo de produtos e de orçamentos do projeto.
pub const MAX_ITEMS: usize = 1000;
/// Máximo de coberturas por orçamento.
pub const MAX_SCOPE_KEYS: usize = 1000;
/// Máximo de vendas e de desembolsos num mesmo mês.
pub const MAX_ROWS_PER_MONTH: usize = 1000;
/// Máximo de parcelas de desenvolvimento, residual e aquisição somadas.
pub const MAX_ROWS: usize = 20000;

fn protocol() -> Value {
    serde_json::from_str(include_str!("../../../../../protocols/urban-involutive/1.0.0.json"))
        .expect("bundled involutive protocol")
}

/// Versão e hash canônico do contrato do involutivo.
pub fn contract() -> Contract {
    Contract {
        version: "1.0.0".into(),
        sha256: crate::canonical::canonical_hash(&protocol()).expect("finite involutive protocol"),
    }
}

/// Unidade física do produto: unidades inteiras ou área privativa em metros quadrados.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Unit {
    Un,
    M2,
}

/// Produto do aproveitamento: estoque e preço unitário constante, com fonte.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Product {
    pub id: String,
    pub designation: String,
    pub unit: Unit,
    pub total_quantity: String,
    pub unit_price: String,
    pub source: SourceEvidence,
}

/// Categoria do orçamento próprio do projeto. Terreno, financiamento e lucro do empreendedor não
/// são categorias: o terreno é a incógnita, o projeto não tem financiamento específico e a
/// remuneração do empreendedor está na taxa.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum BudgetKind {
    Construction,
    Infrastructure,
    Marketing,
    OperationTax,
    Reinvestment,
}

/// Orçamento próprio do projeto, com coberturas que nenhum outro orçamento repete.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Budget {
    pub id: String,
    pub kind: BudgetKind,
    pub description: String,
    pub scope_keys: Vec<String>,
    pub amount: String,
    pub source: SourceEvidence,
}

/// Aproveitamento hipotético declarado: produtos e orçamentos.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Project {
    pub declaration: String,
    pub source: SourceEvidence,
    pub products: Vec<Product>,
    pub budgets: Vec<Budget>,
}

/// Venda de uma quantidade de produto no fim do mês (ou na data-base, no mês 0).
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Sale {
    pub id: String,
    pub month: u32,
    pub product_id: String,
    pub quantity: String,
    pub source: SourceEvidence,
}

/// Desembolso de uma parcela de orçamento no mês.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Payment {
    pub id: String,
    pub month: u32,
    pub budget_id: String,
    pub amount: String,
    pub source: SourceEvidence,
}

/// Encargo de aquisição proporcional ao terreno, `αt·V0` no mês `t`. Não é parcela do preço.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AcquisitionCharge {
    pub id: String,
    pub month: u32,
    pub coefficient: String,
    pub source: SourceEvidence,
}

/// Encerramento do horizonte. Exatamente uma alternativa; nenhuma é presumida.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(
    tag = "kind",
    rename_all = "snake_case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum Residual {
    /// Venda do estoque remanescente aos preços do projeto, menos as despesas de saída.
    RemainingStockSale { exit_expenses: Vec<ExitExpense>, source: SourceEvidence },
    /// Renda dos 12 meses posteriores a H do estoque mantido, capitalizada pela taxa de saída.
    PostHorizonCapitalization {
        retained_product_ids: Vec<String>,
        monthly_net_income: Vec<String>,
        income_source: SourceEvidence,
        stabilization: SourceEvidence,
        exit_capitalization_rate: Box<CapitalizationRate>,
    },
    /// Ausência de residual, com justificativa expressa.
    NoneJustified { justification: SourceEvidence },
}

/// Premissas do involutivo.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Involutive {
    pub monetary_basis: MonetaryBasis,
    pub horizon_months: u32,
    pub discount_rate: DiscountRate,
    pub project: Project,
    pub sales: Vec<Sale>,
    pub payments: Vec<Payment>,
    pub residual: Residual,
    pub acquisition_charges: Vec<AcquisitionCharge>,
}

/// Mês descontado: receitas, desembolsos, fluxo líquido, fator e valor presente.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Line {
    pub month: u32,
    pub kind: PeriodKind,
    pub instant: String,
    pub discount_exponent_months: u32,
    pub revenue: Amount,
    pub payments: Amount,
    pub net_cash_flow: Amount,
    pub discount_factor: Published,
    pub present_value: Published,
}

/// Estoque de um produto no fim de H; a quantidade é exata, nunca arredondada.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Stock {
    pub product_id: String,
    pub unit: Unit,
    pub total_quantity: String,
    pub sold_quantity: String,
    pub remaining_quantity: String,
}

/// Valor presente do desenvolvimento sem terreno: fluxos mais residual.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Development {
    pub flows_present_value: Published,
    pub residual_present_value: Published,
    pub present_value: Published,
}

/// Encargo descontado: `αt·DFt`.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChargeLine {
    pub id: String,
    pub month: u32,
    pub coefficient: String,
    pub discount_factor: Published,
    pub weighted_coefficient: Published,
}

/// Equação linear de aquisição e sua reconciliação.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Acquisition {
    pub equation: String,
    pub charges: Vec<ChargeLine>,
    pub weighted_coefficient_sum: Published,
    pub denominator: Published,
    pub charges_present_value: Published,
    /// `V0 + VP(encargos)`, que reproduz `P` exatamente.
    pub reconciliation: Published,
}

/// Involutivo conferido. Não qualifica fontes, projeto, família ou caso e não habilita adoção.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Valuation {
    pub contract: Contract,
    pub precision: DcfPrecision,
    pub monetary_basis: MonetaryBasis,
    pub horizon_months: u32,
    pub discount_rate: DiscountRateView,
    pub periods: Vec<Line>,
    pub stock: Vec<Stock>,
    pub residual: ResidualLine,
    pub development: Development,
    pub acquisition: Acquisition,
    /// Valor do terreno `V0` na data-base.
    pub value: Published,
    pub pending_premises: Vec<String>,
    pub refusals: Vec<Refusal>,
    pub adoption_eligible: bool,
}

const EQUATION: &str = "V0 = P / (1 + Σ αt·DFt)";

fn nonnegative(value: &str, role: &str) -> Result<Decimal> {
    let amount = decimal::parse(value)?;
    if amount < Decimal::ZERO {
        return Err(invalid(&format!("{role} não pode ser negativo.")));
    }
    Ok(amount)
}

fn unique<'a>(ids: impl IntoIterator<Item = &'a String>, message: &str) -> Result<()> {
    let mut seen = BTreeSet::new();
    for id in ids {
        text(id, message)?;
        if !seen.insert(id) {
            return Err(invalid(message));
        }
    }
    Ok(())
}

/// Produtos do projeto por identificador, com estoque e preço unitário.
type Products<'a> = BTreeMap<&'a str, (&'a Product, Decimal, Decimal)>;

/// O estoque declarado na renda posterior a H é exatamente o que sobra das vendas.
fn retained_stock(
    declared: &[String],
    products: &Products,
    remaining: &BTreeSet<&String>,
) -> Result<()> {
    let refuse = |reason: &str| {
        Err(invalid(&format!("A renda posterior a H é só do estoque ainda mantido: {reason}.")))
    };
    let mut selected = BTreeSet::new();
    for id in declared {
        if !products.contains_key(id.as_str()) {
            return refuse(&format!("o produto {id} não está declarado no projeto"));
        }
        if !remaining.contains(id) {
            return refuse(&format!(
                "o produto {id} não tem estoque no fim do horizonte, e o vendido não volta como ativo terminal"
            ));
        }
        if !selected.insert(id) {
            return refuse(&format!("o produto {id} aparece mais de uma vez"));
        }
    }
    if let Some(id) = remaining.difference(&selected).next() {
        return refuse(&format!("falta o produto {id}, que tem estoque no fim do horizonte"));
    }
    if remaining.is_empty() {
        return refuse("nenhum produto tem estoque no fim do horizonte");
    }
    Ok(())
}

/// Mês do projeto antes do desconto: o instante, o fluxo e a soma dos coeficientes de aquisição.
struct ProjectMonth {
    instant: String,
    revenue: Amount,
    payments: Amount,
    net: Decimal,
    coefficient: Decimal,
}

/// O que o involutivo confere antes de descontar: as premissas já lidas e conferidas.
struct CheckedPremises {
    declared: Decimal,
    growth: MonthlyGrowth,
    discount_rate: DiscountRateView,
    /// Os meses `0..=H`, na ordem.
    months: Vec<ProjectMonth>,
    stock: Vec<Stock>,
    formation: ResidualFormation,
    residual_value: Fraction,
}

impl Residual {
    fn named_sources(&self) -> Vec<(String, &SourceEvidence)> {
        match self {
            Self::RemainingStockSale { exit_expenses, source } => {
                std::iter::once(("residual:sale".to_string(), source))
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
        }
    }
}

impl Involutive {
    /// Cada fonte citada, com o caminho que a nomeia nas pendências.
    fn named_sources(&self) -> Vec<(String, &SourceEvidence)> {
        let rate = &self.discount_rate;
        let mut named = vec![
            ("discountRate".to_string(), &rate.source),
            ("project".to_string(), &self.project.source),
        ];
        if let Some(justification) = &rate.nonpositive_justification {
            named.push(("discountRateJustification".into(), justification));
        }
        named
            .extend(self.project.products.iter().map(|p| (format!("product:{}", p.id), &p.source)));
        named.extend(self.project.budgets.iter().map(|b| (format!("budget:{}", b.id), &b.source)));
        named.extend(self.sales.iter().map(|s| (format!("sale:{}", s.id), &s.source)));
        named.extend(self.payments.iter().map(|p| (format!("payment:{}", p.id), &p.source)));
        named.extend(self.residual.named_sources());
        named.extend(
            self.acquisition_charges
                .iter()
                .map(|c| (format!("acquisitionCharge:{}", c.id), &c.source)),
        );
        named
    }

    /// Fontes citadas pelas premissas, para que o núcleo confira as evidências do caso.
    pub fn sources(&self) -> Vec<&SourceEvidence> {
        self.named_sources().into_iter().map(|(_, source)| source).collect()
    }

    fn month(&self, month: u32, what: &str, id: &str) -> Result<()> {
        let horizon = self.horizon_months;
        if month > horizon {
            return Err(invalid(&format!(
                "{what} {id} no mês {month}, fora do horizonte 0..{horizon}."
            )));
        }
        Ok(())
    }

    /// Confere o projeto e devolve os produtos por identificador.
    fn products(&self) -> Result<Products<'_>> {
        let project = &self.project;
        text(&project.declaration, "Declare o aproveitamento hipotético do projeto.")?;
        if project.products.is_empty() || project.products.len() > MAX_ITEMS {
            return Err(invalid("O projeto declara de 1 a 1000 produtos."));
        }
        if project.budgets.is_empty() || project.budgets.len() > MAX_ITEMS {
            return Err(invalid("O projeto declara de 1 a 1000 orçamentos próprios."));
        }
        unique(project.products.iter().map(|p| &p.id), "Produtos exigem identificador único.")?;
        let mut products = BTreeMap::new();
        for product in &project.products {
            text(&product.designation, "Produto sem designação.")?;
            let quantity = nonnegative(&product.total_quantity, "O estoque do produto")?;
            let price = nonnegative(&product.unit_price, "O preço unitário")?;
            if product.unit == Unit::Un && !quantity.fract().is_zero() {
                return Err(invalid("Produto vendido por unidade tem estoque inteiro."));
            }
            products.insert(product.id.as_str(), (product, quantity, price));
        }
        Ok(products)
    }

    /// Confere os orçamentos e devolve o valor declarado de cada um.
    fn budgets(&self) -> Result<BTreeMap<&str, Decimal>> {
        let budgets = &self.project.budgets;
        unique(budgets.iter().map(|b| &b.id), "Orçamentos exigem identificador único.")?;
        let mut scopes = BTreeSet::new();
        let mut declared = BTreeMap::new();
        for budget in budgets {
            text(&budget.description, "Orçamento sem descrição.")?;
            if budget.scope_keys.is_empty() || budget.scope_keys.len() > MAX_SCOPE_KEYS {
                return Err(invalid("Cada orçamento declara de 1 a 1000 coberturas."));
            }
            for key in &budget.scope_keys {
                text(key, "Cobertura de orçamento vazia.")?;
                if !scopes.insert(key) {
                    return Err(invalid(
                        "Cobertura repetida entre orçamentos: o mesmo serviço seria contado duas vezes.",
                    ));
                }
            }
            declared.insert(budget.id.as_str(), nonnegative(&budget.amount, "O orçamento")?);
        }
        Ok(declared)
    }

    /// Confere projeto, absorção, desembolsos, residual, encargos e taxa sem descontar nenhum
    /// fluxo. As recusas que dependem de um fator ou valor presente só aparecem em
    /// [`Involutive::value`].
    pub fn check(&self) -> Result<()> {
        self.checked_premises().map(|_| ())
    }

    fn checked_premises(&self) -> Result<CheckedPremises> {
        let basis = &self.monetary_basis;
        let base = basis.base_date()?;
        let horizon = self.horizon_months;
        if horizon == 0 || horizon > schedule::MAX_HORIZON_MONTHS {
            return Err(invalid("O horizonte do involutivo deve ter de 1 a 1200 meses."));
        }
        for (_, source) in self.named_sources() {
            source.validate()?;
        }
        let products = self.products()?;
        let budgets = self.budgets()?;
        let months = horizon as usize + 1;
        let mut revenue = vec![Decimal::ZERO; months];
        let mut outflow = vec![Decimal::ZERO; months];
        let mut rows_per_month = vec![(0usize, 0usize); months];

        unique(self.sales.iter().map(|s| &s.id), "Vendas exigem identificador único.")?;
        let mut sold: BTreeMap<&str, Decimal> = BTreeMap::new();
        for sale in &self.sales {
            self.month(sale.month, "Venda", &sale.id)?;
            let (product, total, price) =
                products.get(sale.product_id.as_str()).ok_or_else(|| {
                    invalid(&format!(
                        "Venda {}: o produto {} não está declarado no projeto.",
                        sale.id, sale.product_id
                    ))
                })?;
            let quantity = nonnegative(&sale.quantity, "A quantidade vendida")?;
            if quantity.is_zero() || (product.unit == Unit::Un && !quantity.fract().is_zero()) {
                return Err(invalid("Quantidade vendida nula ou incompatível com a unidade."));
            }
            let accumulated = sold.entry(product.id.as_str()).or_insert(Decimal::ZERO);
            *accumulated = decimal::add(*accumulated, quantity)?;
            if *accumulated > *total {
                return Err(invalid(&format!(
                    "Venda {}: a absorção acumulada excede o estoque do produto {}.",
                    sale.id, product.id
                )));
            }
            let month = sale.month as usize;
            revenue[month] = decimal::add(revenue[month], decimal::mul(quantity, *price)?)?;
            rows_per_month[month].0 += 1;
        }

        unique(self.payments.iter().map(|p| &p.id), "Desembolsos exigem identificador único.")?;
        let mut allocated: BTreeMap<&str, Decimal> = BTreeMap::new();
        for payment in &self.payments {
            self.month(payment.month, "Desembolso", &payment.id)?;
            if !budgets.contains_key(payment.budget_id.as_str()) {
                return Err(invalid(&format!(
                    "Desembolso {}: o orçamento {} não está declarado no projeto.",
                    payment.id, payment.budget_id
                )));
            }
            let amount = nonnegative(&payment.amount, "O desembolso")?;
            let total = allocated.entry(payment.budget_id.as_str()).or_insert(Decimal::ZERO);
            *total = decimal::add(*total, amount)?;
            let month = payment.month as usize;
            outflow[month] = decimal::add(outflow[month], amount)?;
            rows_per_month[month].1 += 1;
        }
        if rows_per_month
            .iter()
            .any(|(sales, payments)| *sales > MAX_ROWS_PER_MONTH || *payments > MAX_ROWS_PER_MONTH)
        {
            return Err(invalid("Cada mês admite até 1000 vendas e 1000 desembolsos."));
        }
        for (id, amount) in &budgets {
            if allocated.get(id).copied().unwrap_or(Decimal::ZERO) != *amount {
                return Err(invalid(&format!(
                    "Os desembolsos não conciliam o orçamento {id}: devem somar exatamente o valor orçado, sem omissão nem parcela duplicada."
                )));
            }
        }

        let mut stock = Vec::with_capacity(products.len());
        let mut remaining_value = Decimal::ZERO;
        let mut retained = BTreeSet::new();
        for product in &self.project.products {
            let (_, total, price) = products[product.id.as_str()];
            let sold = sold.get(product.id.as_str()).copied().unwrap_or(Decimal::ZERO);
            let remaining = decimal::sub(total, sold)?;
            if remaining > Decimal::ZERO {
                retained.insert(&product.id);
            }
            remaining_value = decimal::add(remaining_value, decimal::mul(remaining, price)?)?;
            stock.push(Stock {
                product_id: product.id.clone(),
                unit: product.unit,
                total_quantity: total.to_string(),
                sold_quantity: sold.to_string(),
                remaining_quantity: remaining.to_string(),
            });
        }

        let (formation, residual_value) = match &self.residual {
            Residual::RemainingStockSale { exit_expenses, .. } => {
                dcf::sale(remaining_value, exit_expenses)?
            }
            Residual::PostHorizonCapitalization {
                retained_product_ids,
                monthly_net_income,
                exit_capitalization_rate,
                ..
            } => {
                retained_stock(retained_product_ids, &products, &retained)?;
                dcf::post_horizon(monthly_net_income, exit_capitalization_rate, basis, horizon)?
            }
            Residual::NoneJustified { justification } => dcf::none_justified(justification),
        };
        let residual_rows = match &self.residual {
            Residual::RemainingStockSale { exit_expenses, .. } => exit_expenses.len(),
            Residual::PostHorizonCapitalization { .. } => dcf::POST_HORIZON_MONTHS as usize,
            Residual::NoneJustified { .. } => 0,
        };

        unique(
            self.acquisition_charges.iter().map(|c| &c.id),
            "Encargos de aquisição exigem identificador único.",
        )?;
        let mut coefficients = vec![Decimal::ZERO; months];
        for charge in &self.acquisition_charges {
            self.month(charge.month, "Encargo de aquisição", &charge.id)?;
            let alpha = nonnegative(&charge.coefficient, "O coeficiente do encargo")?;
            let month = charge.month as usize;
            coefficients[month] = decimal::add(coefficients[month], alpha)?;
        }
        if self.sales.len() + self.payments.len() + residual_rows + self.acquisition_charges.len()
            > MAX_ROWS
        {
            return Err(invalid("O involutivo admite até 20000 parcelas no total."));
        }

        let (declared, growth) = dcf::monthly_growth(&self.discount_rate, basis)?;
        let discount_rate = DiscountRateView::of(&self.discount_rate, declared, &growth)?;
        let months = (0..=horizon)
            .zip(revenue.into_iter().zip(outflow).zip(coefficients))
            .map(|(month, ((revenue, outflow), coefficient))| {
                Ok(ProjectMonth {
                    instant: schedule::add_months(base, month)?,
                    revenue: Amount::of(revenue)?,
                    payments: Amount::of(outflow)?,
                    net: decimal::sub(revenue, outflow)?,
                    coefficient,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(CheckedPremises {
            declared,
            growth,
            discount_rate,
            months,
            stock,
            formation,
            residual_value,
        })
    }

    /// Confere as premissas e resolve a equação de aquisição; recusa em vez de arredondar a zero.
    pub fn value(&self) -> Result<Valuation> {
        let CheckedPremises {
            declared,
            growth,
            discount_rate,
            months,
            stock,
            formation,
            residual_value,
        } = self.checked_premises()?;
        let mut flows = Discounter::new(&growth);
        let mut weights = Discounter::new(&growth);
        let charge_months: BTreeSet<u32> =
            self.acquisition_charges.iter().map(|c| c.month).collect();
        let mut factors: BTreeMap<u32, Interval> = BTreeMap::new();
        let mut periods = Vec::with_capacity(months.len());
        let mut last = None;
        for (month, ProjectMonth { instant, revenue, payments, net, coefficient }) in
            (0u32..).zip(months)
        {
            let line = flows.discount(month, net)?;
            weights.discount(month, coefficient)?;
            if charge_months.contains(&month) {
                factors.insert(month, line.factor.clone());
            }
            periods.push(Line {
                month,
                kind: if month == 0 { PeriodKind::Initial } else { PeriodKind::EndOfMonth },
                instant: instant.clone(),
                discount_exponent_months: month,
                revenue,
                payments,
                net_cash_flow: Amount::of(net)?,
                discount_factor: numeric::publish(&line.factor, Kind::Factor)?,
                present_value: numeric::publish(&line.present_value, Kind::Money)?,
            });
            last = Some(instant);
        }
        let residual = flows.at_last(&residual_value)?;
        let flows_total = flows.total()?;
        let development = flows_total.add(&residual.present_value)?;

        let weighted = weights.total()?;
        let denominator = Interval::exact(Fraction::one()).add(&weighted)?;
        let land = development.div_positive(&denominator)?;
        let charges_present_value = land.mul_nonnegative(&weighted)?;
        let reconciliation = land.add(&charges_present_value)?;
        if !reconciliation.same_point(&development)? {
            return Err(invalid("A reconciliação V0 + VP(encargos) = P não fecha."));
        }
        let charges = self
            .acquisition_charges
            .iter()
            .map(|charge| {
                let factor = &factors[&charge.month];
                let alpha = Fraction::decimal(decimal::parse(&charge.coefficient)?);
                Ok(ChargeLine {
                    id: charge.id.clone(),
                    month: charge.month,
                    coefficient: charge.coefficient.clone(),
                    discount_factor: numeric::publish(factor, Kind::Factor)?,
                    weighted_coefficient: numeric::publish(&factor.scale(&alpha)?, Kind::Factor)?,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        let value = numeric::publish(&land, Kind::Money)?;

        let mut pending: Vec<String> = self
            .named_sources()
            .into_iter()
            .filter(|(_, source)| source.state == SourceState::Pending)
            .map(|(path, _)| path)
            .collect();
        pending.sort();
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
            precision: DcfPrecision::current(),
            monetary_basis: self.monetary_basis.clone(),
            horizon_months: self.horizon_months,
            discount_rate,
            residual: ResidualLine {
                month: self.horizon_months,
                instant: last.ok_or_else(|| invalid("Involutivo sem períodos."))?,
                discount_exponent_months: self.horizon_months,
                formation,
                discount_factor: numeric::publish(&residual.factor, Kind::Factor)?,
                present_value: numeric::publish(&residual.present_value, Kind::Money)?,
            },
            periods,
            stock,
            development: Development {
                flows_present_value: numeric::publish(&flows_total, Kind::Money)?,
                residual_present_value: numeric::publish(&residual.present_value, Kind::Money)?,
                present_value: numeric::publish(&development, Kind::Money)?,
            },
            acquisition: Acquisition {
                equation: EQUATION.into(),
                charges,
                weighted_coefficient_sum: numeric::publish(&weighted, Kind::Factor)?,
                denominator: numeric::publish(&denominator, Kind::Factor)?,
                charges_present_value: numeric::publish(&charges_present_value, Kind::Money)?,
                reconciliation: numeric::publish(&reconciliation, Kind::Money)?,
            },
            value,
            pending_premises: pending,
            refusals,
            adoption_eligible: false,
        })
    }
}
