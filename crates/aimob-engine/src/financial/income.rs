//! Contratos monetários da frente de renda (R1): base monetária, taxas tipadas e fontes das
//! premissas. Declarações nunca qualificam fonte, família ou caso, nem habilitam adoção.
//!
//! Recuperado de `aimob-privado@85cf6cf5` (`financial/income.rs`) e reduzido ao que é comum às
//! famílias de renda: a formação da renda e a capitalização (R2), o DCF (R3) e o involutivo (R4)
//! partem destes tipos, sem redefinir moeda, data-base, regime ou taxa.
pub mod capitalization;
pub mod dcf;
pub mod dcf_numeric;
pub mod involutive;
pub mod scenarios;
pub mod schedule;

use super::decimal;
use crate::{EngineError, factors::source_contract};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

type Result<T> = std::result::Result<T, EngineError>;

fn invalid(message: &str) -> EngineError {
    EngineError::Domain(message.into())
}

/// Texto profissional identificado, não vazio, até 4000 caracteres.
fn text(value: &str, message: &str) -> Result<()> {
    if value.trim().is_empty() || value.chars().count() > 4000 {
        Err(invalid(message))
    } else {
        Ok(())
    }
}

/// Moeda do contrato. Só o real brasileiro é admitido; outra moeda exige contrato próprio.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub enum Currency {
    #[serde(rename = "BRL")]
    Brl,
}

/// Base de valores: real (poder de compra da data-base) ou nominal (moeda corrente de cada data).
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Regime {
    Real,
    Nominal,
}

/// Moeda, data-base e regime que todos os valores e taxas do cenário compartilham.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MonetaryBasis {
    pub currency: Currency,
    pub base_date: String,
    pub regime: Regime,
}

impl MonetaryBasis {
    /// Data-base civil válida, devolvida como (ano, mês, dia).
    pub fn base_date(&self) -> Result<(i32, u32, u32)> {
        source_contract::date(&self.base_date)
    }
}

/// Estado documental de uma premissa: declarada com data de apuração ou explicitamente pendente.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SourceState {
    Declared,
    Pending,
}

/// Fonte de uma premissa: declaração, data de apuração e evidências do próprio caso. O núcleo
/// confere que cada evidência citada existe no caso; o motor só valida a forma.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SourceEvidence {
    pub state: SourceState,
    pub statement: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ascertained_at: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub evidence_ids: Vec<String>,
}

/// Fonte citada e o caminho que a nomeia no contrato: o id da premissa quando ela tem um
/// (`expense:iptu`) ou o nome do campo (`flows`). O mesmo caminho nomeia as pendências e, no
/// núcleo, a fonte que cita evidência de outro caso.
pub type NamedSource<'a> = (String, &'a SourceEvidence);

/// Caminhos das fontes pendentes, na ordem em que foram nomeadas.
fn pending_paths(named: Vec<NamedSource<'_>>) -> Vec<String> {
    named
        .into_iter()
        .filter(|(_, source)| source.state == SourceState::Pending)
        .map(|(path, _)| path)
        .collect()
}

impl SourceEvidence {
    pub fn validate(&self) -> Result<()> {
        text(&self.statement, "A fonte da premissa exige declaração de até 4000 caracteres.")?;
        if self.state == SourceState::Declared && self.ascertained_at.is_none() {
            return Err(invalid(
                "Premissa declarada exige data de apuração; sem ela, marque-a como pendente.",
            ));
        }
        if let Some(date) = &self.ascertained_at {
            source_contract::date(date)?;
        }
        if self.evidence_ids.len() > 64 {
            return Err(invalid("A fonte da premissa cita no máximo 64 evidências."));
        }
        let mut seen = std::collections::BTreeSet::new();
        if !self.evidence_ids.iter().all(|id| seen.insert(id)) {
            return Err(invalid("A fonte da premissa repete uma evidência."));
        }
        Ok(())
    }
}

/// Período ao qual a taxa efetiva se refere. Nenhuma conversão entre períodos é feita aqui:
/// a equivalência efetiva pertence ao contrato do DCF (R3).
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RatePeriod {
    Monthly,
    Annual,
}

/// Taxa efetiva tipada: valor decimal exato, período e regime explícitos, com fonte.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Rate {
    pub value: String,
    pub period: RatePeriod,
    pub regime: Regime,
    pub source: SourceEvidence,
}

impl Rate {
    fn validate(&self, basis: &MonetaryBasis, role: &str) -> Result<Decimal> {
        let value = decimal::parse(&self.value)?;
        if self.regime != basis.regime {
            return Err(invalid(&format!(
                "A taxa {role} deve estar na mesma base real/nominal dos valores do cenário."
            )));
        }
        self.source.validate()?;
        Ok(value)
    }
}

/// Taxa de desconto do cenário. Zero ou negativa (acima de −100%) só com fundamentação própria.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DiscountRate {
    pub value: String,
    pub period: RatePeriod,
    pub regime: Regime,
    pub source: SourceEvidence,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nonpositive_justification: Option<SourceEvidence>,
}

impl DiscountRate {
    /// A taxa sem a fundamentação de exceção, na forma comum a todas as taxas.
    pub fn rate(&self) -> Rate {
        Rate {
            value: self.value.clone(),
            period: self.period,
            regime: self.regime,
            source: self.source.clone(),
        }
    }

    pub fn validate(&self, basis: &MonetaryBasis) -> Result<Decimal> {
        let value = self.rate().validate(basis, "de desconto")?;
        if value <= -Decimal::ONE {
            return Err(invalid("A taxa de desconto deve ser maior que −100%."));
        }
        match (&self.nonpositive_justification, value <= Decimal::ZERO) {
            (None, true) => {
                Err(invalid("Taxa de desconto zero ou negativa exige fundamentação específica."))
            }
            (Some(_), false) => Err(invalid(
                "A fundamentação de taxa não positiva não se aplica a uma taxa positiva.",
            )),
            (Some(justification), true) => justification.validate().map(|()| value),
            (None, false) => Ok(value),
        }
    }
}

/// Taxa de capitalização da renda, distinta da taxa de desconto; sempre positiva.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(transparent)]
pub struct CapitalizationRate(pub Rate);

impl CapitalizationRate {
    pub fn validate(&self, basis: &MonetaryBasis) -> Result<Decimal> {
        let value = self.0.validate(basis, "de capitalização")?;
        if value <= Decimal::ZERO {
            return Err(invalid("A taxa de capitalização deve ser positiva."));
        }
        Ok(value)
    }
}
