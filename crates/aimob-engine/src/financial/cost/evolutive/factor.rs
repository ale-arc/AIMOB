//! Fator de comercialização (FC): inferido, justificado ou arbitrado, nunca omitido como 1.
//!
//! Conferido contra a decisão canônica (#660, seção 6): o inferido aponta um estudo identificado
//! da mesma data-base e com o mesmo resultado; justificativa e arbitramento ficam com o nome que
//! têm. Não há estimador aqui.
use super::super::{Declaration, Price, Result, invalid, text, unique_evidence};
use super::{Premises, Refusal};
use crate::factors::source_contract;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FactorNature {
    Inferred,
    Justified,
    Arbitrated,
}

impl FactorNature {
    /// Maior nível do item 3 da Tabela 10 que a natureza do fator sustenta.
    pub(super) fn supported_grade(self) -> u8 {
        match self {
            Self::Inferred => 3,
            Self::Justified => 2,
            Self::Arbitrated => 1,
        }
    }
}

/// Estudo de mercado que inferiu o fator.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FactorStudy {
    pub market: String,
    pub data: String,
    pub method: String,
    pub base_date: String,
    pub result: Price,
    pub limits: String,
    pub author: Declaration,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub evidence_ids: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CommercialFactor {
    pub nature: FactorNature,
    /// Fator adimensional, estritamente positivo.
    pub amount: Price,
    pub statement: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub study: Option<FactorStudy>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub evidence_ids: Vec<String>,
}

impl CommercialFactor {
    pub(super) fn evidence_ids(&self) -> impl Iterator<Item = &String> {
        self.evidence_ids.iter().chain(
            self.study
                .iter()
                .flat_map(|study| study.evidence_ids.iter().chain(&study.author.evidence_ids)),
        )
    }

    pub(super) fn examine(
        &self,
        base_date: &str,
        premises: &mut Premises,
    ) -> Result<Option<Decimal>> {
        text(&self.statement, "O fator de comercialização exige justificativa.")?;
        unique_evidence(&self.evidence_ids)?;
        let amount = self.amount.amount("O fator de comercialização")?;
        if amount == Some(Decimal::ZERO) {
            return Err(invalid("O fator de comercialização deve ser positivo."));
        }
        match (self.nature, &self.study) {
            (FactorNature::Inferred, Some(study)) => {
                study.validate(base_date, amount, premises)?;
            }
            (FactorNature::Inferred, None) => {
                return Err(invalid("O fator inferido exige o estudo de mercado identificado."));
            }
            (_, Some(_)) => {
                return Err(invalid(
                    "Só o fator inferido leva estudo; justificado e arbitrado não são inferência.",
                ));
            }
            (_, None) => {}
        }
        if amount.is_none() {
            premises.pending("commercialFactor:amount".into());
            premises.refuse(Refusal::FactorUnavailable);
        }
        Ok(amount)
    }
}

impl FactorStudy {
    fn validate(
        &self,
        base_date: &str,
        factor: Option<Decimal>,
        premises: &mut Premises,
    ) -> Result<()> {
        for value in [&self.market, &self.data, &self.method, &self.limits] {
            text(value, "O estudo do fator exige mercado, dados, método e limites.")?;
        }
        unique_evidence(&self.evidence_ids)?;
        self.author.validate()?;
        source_contract::date(&self.base_date)?;
        if self.base_date != base_date {
            return Err(invalid("O estudo do fator deve ter a data-base do caso."));
        }
        if self.result.amount("O resultado do estudo")? != factor {
            return Err(invalid("O fator inferido deve ser o resultado do estudo."));
        }
        premises.require(&self.author, || "commercialFactor:study:author".into());
        Ok(())
    }
}
