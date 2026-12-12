//! Caminho por orçamento: serviços, quantidades e preços de fontes de orçamento, com incidência
//! explícita (taxas ordenadas sobre a base direta ou a anterior, nunca uma soma de percentuais).
use super::coverage::{self, Charge, CoverageItem, Term};
use super::{
    ComponentReproduction, Context, Declaration, ItemRole, PricedItem, Result, SourceData, Stage,
    invalid, nonnegative, text, total,
};
use crate::financial::decimal;
use crate::financial::income::schedule::Amount;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Linha do orçamento: serviço medido ou justificado, ligado a uma linha de preço publicada.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BudgetLine {
    pub id: String,
    pub service_key: String,
    pub quantity: String,
    pub quantity_basis: Declaration,
    pub unit: String,
    pub source_id: String,
    pub row_id: String,
}

/// Papel de uma incidência de custo. O FC do evolutivo não é um deles.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum RateRole {
    Administration,
    ConstructionFinance,
    BuilderRemuneration,
    Bdi,
}

/// Base de incidência: o custo direto ou o valor acumulado até a taxa anterior.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RateBase {
    Direct,
    Previous,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IncidenceRate {
    pub role: RateRole,
    pub base: RateBase,
    pub term: Term,
}

/// Incidência sobre o custo direto: não aplicável, pendente ou taxas declaradas em ordem.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(
    tag = "state",
    rename_all = "snake_case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum Incidence {
    NotApplicable { statement: String },
    Pending { statement: String },
    Declared { rates: Vec<IncidenceRate> },
}

/// Componente quantificado por orçamento.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Budget {
    pub id: String,
    pub designation: String,
    pub scope_keys: Vec<String>,
    pub lines: Vec<BudgetLine>,
    pub incidence: Incidence,
    pub coverage: Vec<CoverageItem>,
}

/// Linha calculada: preço publicado e total, ou indisponível.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LineAmount {
    pub id: String,
    pub service_key: String,
    pub quantity: String,
    pub unit: String,
    pub source_id: String,
    pub row_id: String,
    pub unit_cost: Option<String>,
    pub amount: Option<Amount>,
}

/// Memória do orçamento: linhas, custo direto e incidências.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BudgetDetail {
    pub lines: Vec<LineAmount>,
    pub direct: Option<Amount>,
    pub incidence: Vec<Stage>,
}

fn role_name(role: RateRole) -> &'static str {
    match role {
        RateRole::Administration => "administration",
        RateRole::ConstructionFinance => "construction_finance",
        RateRole::BuilderRemuneration => "builder_remuneration",
        RateRole::Bdi => "bdi",
    }
}

impl Budget {
    pub(super) fn evidence_ids(&self) -> Box<dyn Iterator<Item = &String> + '_> {
        let lines = self.lines.iter().flat_map(|line| &line.quantity_basis.evidence_ids);
        let terms = match &self.incidence {
            Incidence::Declared { rates } => rates.iter().collect(),
            _ => Vec::new(),
        }
        .into_iter()
        .flat_map(|rate| &rate.term.evidence_ids);
        let coverage = self.coverage.iter().flat_map(|item| &item.evidence_ids);
        Box::new(lines.chain(terms).chain(coverage))
    }

    /// Precifica o orçamento; `role` diz se ele é componente ou recomposição.
    pub(super) fn reproduce(
        &self,
        role: ItemRole,
        context: &mut Context<'_>,
    ) -> Result<ComponentReproduction> {
        let item = PricedItem { role, id: &self.id };
        text(&self.designation, "Componente exige designação.")?;
        if self.lines.is_empty() {
            return Err(invalid("Orçamento exige linhas de serviço identificadas."));
        }
        let scope: BTreeSet<_> = self.scope_keys.iter().collect();
        let mut ids = BTreeSet::new();
        let mut services = BTreeSet::new();
        let mut lines = Vec::with_capacity(self.lines.len());
        let mut sources = Vec::new();
        for line in &self.lines {
            text(&line.id, "Linha de orçamento exige identificador.")?;
            line.quantity_basis.validate()?;
            if !ids.insert(&line.id) || !services.insert(&line.service_key) {
                return Err(invalid("Linha ou serviço repetido no orçamento."));
            }
            if !scope.contains(&line.service_key) {
                return Err(invalid("Serviço fora do escopo declarado do componente."));
            }
            let quantity = nonnegative(&line.quantity, "A quantidade")?;
            let source = context.source(&line.source_id)?;
            let SourceData::Budget { rows } = &source.data else {
                return Err(invalid(
                    "Linha de orçamento não usa preço CUB por coincidência numérica.",
                ));
            };
            let row = rows
                .iter()
                .find(|row| row.id == line.row_id)
                .ok_or_else(|| invalid("Linha de preço inexistente na fonte citada."))?;
            if row.unit != line.unit || row.service_key != line.service_key {
                return Err(invalid("Serviço ou unidade da linha diverge do preço publicado."));
            }
            if !sources.iter().any(|known: &&super::Source| known.id == source.id) {
                sources.push(source);
            }
            let price = context.price(source, &row.id, &row.unit_cost)?;
            context.pending_if(line.quantity_basis.pending(), || {
                item.premise(&format!("line:{}:quantityBasis", line.id))
            });
            let amount = price.map(|price| decimal::mul(quantity, price)).transpose()?;
            lines.push((line, price, amount));
        }
        if let Some(uncovered) = self.scope_keys.iter().find(|key| !services.contains(key)) {
            return Err(invalid(&format!(
                "O escopo {uncovered} não tem linha de serviço; seria omissão."
            )));
        }
        let direct = total(lines.iter().map(|(_, _, amount)| *amount))?;
        let rates: &[IncidenceRate] = match &self.incidence {
            Incidence::NotApplicable { statement } | Incidence::Pending { statement } => {
                text(statement, "Incidência exige declaração.")?;
                &[]
            }
            Incidence::Declared { rates } => {
                if rates.is_empty() {
                    return Err(invalid("Incidência declarada exige taxas explícitas."));
                }
                rates
            }
        };
        context.pending_if(matches!(self.incidence, Incidence::Pending { .. }), || {
            item.premise("incidence")
        });
        let mut roles = BTreeSet::new();
        let mut values = Vec::with_capacity(rates.len());
        for rate in rates {
            if !roles.insert(rate.role) {
                return Err(invalid("O mesmo papel de incidência aparece duas vezes."));
            }
            values.push(rate.term.amount("A taxa de incidência")?);
        }
        let charges: Vec<_> =
            rates.iter().map(|rate| Charge { term: &rate.term, deduction: false }).collect();
        coverage::check(context, item, &self.coverage, &charges, &sources)?;
        let mut stages = Vec::new();
        let mut running = match self.incidence {
            Incidence::Pending { .. } => None,
            _ => direct,
        };
        for (rate, value) in rates.iter().zip(values) {
            running = match (running, direct, value) {
                (Some(before), Some(direct), Some(value)) => {
                    let after = match rate.base {
                        RateBase::Previous => {
                            decimal::mul(before, decimal::add(Decimal::ONE, value)?)?
                        }
                        RateBase::Direct => decimal::add(before, decimal::mul(direct, value)?)?,
                    };
                    stages.push(Stage {
                        role: role_name(rate.role).into(),
                        base: match rate.base {
                            RateBase::Direct => "direct",
                            RateBase::Previous => "previous",
                        }
                        .into(),
                        rate: value.to_string(),
                        before: before.to_string(),
                        after: after.to_string(),
                    });
                    Some(after)
                }
                _ => None,
            };
        }
        Ok(ComponentReproduction {
            id: self.id.clone(),
            designation: self.designation.clone(),
            scope_keys: self.scope_keys.clone(),
            budget: Some(BudgetDetail {
                lines: lines
                    .into_iter()
                    .map(|(line, price, amount)| {
                        Ok(LineAmount {
                            id: line.id.clone(),
                            service_key: line.service_key.clone(),
                            quantity: line.quantity.clone(),
                            unit: line.unit.clone(),
                            source_id: line.source_id.clone(),
                            row_id: line.row_id.clone(),
                            unit_cost: price.map(|price| price.to_string()),
                            amount: amount.map(Amount::of).transpose()?,
                        })
                    })
                    .collect::<Result<_>>()?,
                direct: direct.map(Amount::of).transpose()?,
                incidence: stages,
            }),
            cub: None,
            coverage: self.coverage.clone(),
            reproduction: running.map(Amount::of).transpose()?,
        })
    }
}
