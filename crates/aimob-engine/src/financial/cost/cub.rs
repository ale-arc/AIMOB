//! Caminho CUB (NBR 14653-2, 8.3.1.1.3, sujeito à NBR 12721:2006 com as erratas 1 → 2 → 3):
//! `R = (CUB×S + OE + OI + OFe − OFd) × (1+A) × (1+F) × (1+L)` e `C = R/S`.
//!
//! S é a soma exata das áreas medidas vezes o coeficiente explícito de cada uma, com origem
//! própria (calculado, estimado ou parâmetro médio) e sem teto universal. A, F e L são taxas
//! distintas e sucessivas; F é custo financeiro da construção, nunca o FC. OFd só é deduzido
//! quando a publicação demonstra que cobre as fundações diretas.
use super::coverage::{self, Charge, CoverageItem, Term};
use super::{
    ComponentReproduction, Context, Declaration, ItemRole, Price, PricedItem, PublicationState,
    Result, SourceData, Stage, invalid, nonnegative, text,
};
use crate::financial::amount::Amount;
use crate::financial::decimal;
use crate::financial::ratio::{self, DIVISION_POLICY};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Categoria medida da área; a área equivalente é resultado, não categoria de entrada.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AreaKind {
    Real,
    Useful,
    Private,
    Shared,
}

/// Origem do coeficiente de equivalência; cada uma conserva sua natureza.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CoefficientOrigin {
    Calculated,
    Estimated,
    NormativeAverage,
}

/// Área medida e seu coeficiente de equivalência de custo, com critério e desvio declarados.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EquivalentArea {
    pub id: String,
    pub kind: AreaKind,
    pub value: String,
    pub coefficient: Price,
    pub coefficient_origin: CoefficientOrigin,
    pub criterion: Declaration,
    /// Justificativa do afastamento do parâmetro médio, quando houver.
    pub departure: Declaration,
}

/// Complementos monetários do modelo CUB.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Additions {
    #[serde(rename = "OE")]
    pub oe: Term,
    #[serde(rename = "OI")]
    pub oi: Term,
    #[serde(rename = "OFe")]
    pub ofe: Term,
    #[serde(rename = "OFd")]
    pub ofd: Term,
}

/// Taxas sucessivas do modelo CUB.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Rates {
    #[serde(rename = "A")]
    pub a: Term,
    #[serde(rename = "F")]
    pub f: Term,
    #[serde(rename = "L")]
    pub l: Term,
}

/// Componente quantificado pelo CUB.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Cub {
    pub id: String,
    pub designation: String,
    pub scope_keys: Vec<String>,
    pub source_id: String,
    pub row_id: String,
    /// Correspondência entre o projeto-padrão da publicação e a benfeitoria.
    pub matching: Declaration,
    pub areas: Vec<EquivalentArea>,
    pub additions: Additions,
    pub rates: Rates,
    pub coverage: Vec<CoverageItem>,
}

/// Área medida e sua contribuição à área equivalente.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AreaLine {
    pub id: String,
    pub kind: AreaKind,
    pub measured: String,
    pub coefficient: Option<String>,
    pub coefficient_origin: CoefficientOrigin,
    pub equivalent: Option<String>,
}

/// Custo unitário C = R/S, com numerador e denominador originais.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UnitCost {
    pub amount: String,
    pub display2: String,
    pub exact: bool,
    pub numerator: String,
    pub denominator: String,
    pub policy: String,
}

/// Memória do CUB: linha publicada, áreas, complementos e taxas.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CubDetail {
    pub source_id: String,
    pub row_id: String,
    pub standard_project: String,
    pub construction_standard: String,
    pub series: String,
    pub cub: Option<String>,
    pub areas: Vec<AreaLine>,
    pub equivalent_area: Option<String>,
    /// CUB×S + OE + OI + OFe − OFd.
    pub base: Option<Amount>,
    pub incidence: Vec<Stage>,
    pub unit_cost: Option<UnitCost>,
}

impl Cub {
    pub(super) fn evidence_ids(&self) -> Box<dyn Iterator<Item = &String> + '_> {
        let areas = self.areas.iter().flat_map(|area| {
            area.criterion.evidence_ids.iter().chain(&area.departure.evidence_ids)
        });
        let terms = self.terms().into_iter().flat_map(|term| &term.evidence_ids);
        let coverage = self.coverage.iter().flat_map(|item| &item.evidence_ids);
        Box::new(self.matching.evidence_ids.iter().chain(areas).chain(terms).chain(coverage))
    }

    fn terms(&self) -> [&Term; 7] {
        let (additions, rates) = (&self.additions, &self.rates);
        [&additions.oe, &additions.oi, &additions.ofe, &additions.ofd, &rates.a, &rates.f, &rates.l]
    }

    /// O CUB só quantifica componente: a recomposição é sempre um orçamento.
    fn item(&self) -> PricedItem<'_> {
        PricedItem { role: ItemRole::Component, id: &self.id }
    }

    /// Área equivalente S e a memória de cada área; indisponível com coeficiente pendente.
    fn equivalent_area(
        &self,
        context: &mut Context<'_>,
    ) -> Result<(Option<Decimal>, Vec<AreaLine>)> {
        if self.areas.is_empty() {
            return Err(invalid(
                "CUB exige áreas e coeficientes explícitos; real e equivalente não se igualam por omissão.",
            ));
        }
        let mut ids = BTreeSet::new();
        let mut sum = Some(Decimal::ZERO);
        let mut lines = Vec::with_capacity(self.areas.len());
        for area in &self.areas {
            text(&area.id, "Área exige identificador.")?;
            if !ids.insert(&area.id) {
                return Err(invalid("Área repetida no componente."));
            }
            area.criterion.validate()?;
            area.departure.validate()?;
            let measured = nonnegative(&area.value, "A área medida")?;
            let coefficient = area.coefficient.amount("O coeficiente de equivalência")?;
            let item = self.item();
            for (pending, field) in [
                (coefficient.is_none(), "coefficient"),
                (area.criterion.pending(), "criterion"),
                (area.departure.pending(), "departure"),
            ] {
                context.pending_if(pending, || item.premise(&format!("area:{}:{field}", area.id)));
            }
            let equivalent = coefficient.map(|value| decimal::mul(measured, value)).transpose()?;
            sum = match (sum, equivalent) {
                (Some(left), Some(right)) => Some(decimal::add(left, right)?),
                _ => None,
            };
            lines.push(AreaLine {
                id: area.id.clone(),
                kind: area.kind,
                measured: measured.to_string(),
                coefficient: coefficient.map(|value| value.to_string()),
                coefficient_origin: area.coefficient_origin,
                equivalent: equivalent.map(|value| value.to_string()),
            });
        }
        if sum.is_some_and(|area| area <= Decimal::ZERO) {
            return Err(invalid("A área equivalente S deve ser positiva."));
        }
        Ok((sum, lines))
    }

    pub(super) fn reproduce(&self, context: &mut Context<'_>) -> Result<ComponentReproduction> {
        text(&self.designation, "Componente exige designação.")?;
        self.matching.validate()?;
        let source = context.source(&self.source_id)?;
        let SourceData::Cub { rows } = &source.data else {
            return Err(invalid("O CUB não usa linha de fonte de orçamento."));
        };
        let row = rows
            .iter()
            .find(|row| row.id == self.row_id)
            .ok_or_else(|| invalid("Linha CUB inexistente na fonte citada."))?;
        let item = self.item();
        context.pending_if(self.matching.pending(), || item.premise("matching"));
        let cub = context.price(source, &row.id, &row.unit_cost)?;
        let (area, areas) = self.equivalent_area(context)?;
        let terms = self.terms();
        let amounts = [
            "O complemento OE",
            "O complemento OI",
            "O complemento OFe",
            "A dedução OFd",
            "A taxa A",
            "A taxa F",
            "A taxa L",
        ]
        .iter()
        .zip(terms)
        .map(|(role, term)| term.amount(role))
        .collect::<Result<Vec<_>>>()?;
        let charges: Vec<_> = terms
            .iter()
            .map(|term| Charge { term, deduction: std::ptr::eq(*term, &self.additions.ofd) })
            .collect();
        coverage::check(context, item, &self.coverage, &charges, &[source])?;
        let ofd = &self.additions.ofd;
        if amounts[3].is_some_and(|value| !value.is_zero()) {
            match source.publication(&ofd.coverage_key) {
                Some(PublicationState::Excluded) => {
                    return Err(invalid(
                        "Fundações diretas excluídas da publicação não recebem dedução OFd.",
                    ));
                }
                Some(PublicationState::Included) => {}
                _ => context.unreconciled = true,
            }
        }
        let mut stages = Vec::new();
        let mut base = None;
        let mut running = None;
        if let (Some(cub), Some(area), Some(values)) =
            (cub, area, amounts.iter().copied().collect::<Option<Vec<_>>>())
        {
            let additions =
                decimal::add(decimal::add(decimal::mul(cub, area)?, values[0])?, values[1])?;
            let initial = decimal::sub(decimal::add(additions, values[2])?, values[3])?;
            if initial < Decimal::ZERO {
                return Err(invalid(
                    "A dedução tornaria a reprodução negativa; isso exige contrato próprio.",
                ));
            }
            base = Some(initial);
            let mut current = initial;
            for (role, rate) in ["A", "F", "L"].into_iter().zip(&values[4..]) {
                let after = decimal::mul(current, decimal::add(Decimal::ONE, *rate)?)?;
                stages.push(Stage {
                    role: role.into(),
                    base: "previous".into(),
                    rate: rate.to_string(),
                    before: current.to_string(),
                    after: after.to_string(),
                });
                current = after;
            }
            running = Some(current);
        }
        let unit_cost = match (running, area) {
            (Some(total), Some(area)) => {
                let quotient = ratio::divide(total, area)?;
                Some(UnitCost {
                    amount: quotient.value.normalize().to_string(),
                    display2: quotient.display,
                    exact: quotient.exact,
                    numerator: total.normalize().to_string(),
                    denominator: area.normalize().to_string(),
                    policy: DIVISION_POLICY.into(),
                })
            }
            _ => None,
        };
        Ok(ComponentReproduction {
            id: self.id.clone(),
            designation: self.designation.clone(),
            scope_keys: self.scope_keys.clone(),
            budget: None,
            cub: Some(CubDetail {
                source_id: self.source_id.clone(),
                row_id: self.row_id.clone(),
                standard_project: row.standard_project.clone(),
                construction_standard: row.construction_standard.clone(),
                series: row.series.clone(),
                cub: cub.map(|value| value.to_string()),
                areas,
                equivalent_area: area.map(|value| value.normalize().to_string()),
                base: base.map(Amount::of).transpose()?,
                incidence: stages,
                unit_cost,
            }),
            coverage: self.coverage.clone(),
            reproduction: running.map(Amount::of).transpose()?,
        })
    }
}
