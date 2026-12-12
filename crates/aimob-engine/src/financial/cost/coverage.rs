//! Parcelas cobradas e mapa de cobertura de um componente: cada parcela entra exatamente uma vez.
//!
//! Toda parcela (complemento, taxa ou incidência) tem uma chave de cobertura com um único item no
//! mapa do componente, de tratamento coerente com o estado da parcela. O mapa não esconde
//! parcela cobrada nem declara adicional sem parcela, e o que a publicação já inclui não é
//! cobrado de novo.
use super::{Context, PricedItem, PublicationState, Result, Source, invalid, nonnegative, text};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Estado de uma parcela: declarada com valor, não aplicável ou pendente (nunca zero).
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TermState {
    Declared,
    NotApplicable,
    Pending,
}

/// Parcela monetária ou taxa de um componente, ligada a uma chave do mapa de cobertura.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Term {
    pub state: TermState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    pub coverage_key: String,
    pub statement: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub evidence_ids: Vec<String>,
}

impl Term {
    /// Valor da parcela: o declarado, zero só por não aplicabilidade declarada, nada se pendente.
    pub(super) fn amount(&self, role: &str) -> Result<Option<Decimal>> {
        text(&self.coverage_key, "Parcela exige chave de cobertura.")?;
        text(&self.statement, "Parcela exige declaração.")?;
        super::unique_evidence(&self.evidence_ids)?;
        match (self.state, &self.value) {
            (TermState::Declared, Some(value)) => nonnegative(value, role).map(Some),
            (TermState::NotApplicable, None) => Ok(Some(Decimal::ZERO)),
            (TermState::Pending, None) => Ok(None),
            _ => Err(invalid(
                "Parcela declarada exige valor; não aplicável e pendente não levam valor.",
            )),
        }
    }
}

/// Tratamento de uma parcela no componente.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Treatment {
    IncludedInReference,
    Additional,
    NotApplicable,
    Pending,
}

/// Item do mapa de cobertura e incidência do componente.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CoverageItem {
    pub key: String,
    pub treatment: Treatment,
    pub statement: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub evidence_ids: Vec<String>,
}

/// Parcela cobrada no componente. A dedução (OFd) é o oposto de uma cobrança: a inclusão na
/// publicação é o que a autoriza, não uma duplicação.
#[derive(Clone, Copy)]
pub(super) struct Charge<'a> {
    pub term: &'a Term,
    pub deduction: bool,
}

/// Confere o mapa contra as parcelas do componente e as publicações das fontes usadas.
pub(super) fn check(
    context: &mut Context<'_>,
    owner: PricedItem<'_>,
    map: &[CoverageItem],
    charges: &[Charge<'_>],
    sources: &[&Source],
) -> Result<()> {
    let mut items = BTreeMap::new();
    for item in map {
        text(&item.key, "Item de cobertura exige chave.")?;
        text(&item.statement, "Item de cobertura exige declaração.")?;
        super::unique_evidence(&item.evidence_ids)?;
        if items.insert(item.key.as_str(), item).is_some() {
            return Err(invalid("O mapa de cobertura repete uma chave."));
        }
        if item.treatment == Treatment::Pending {
            context.coverage_pending = true;
        }
        let published = sources.iter().filter_map(|source| source.publication(&item.key));
        if item.treatment == Treatment::IncludedInReference
            && published.clone().any(|state| state == PublicationState::Excluded)
        {
            return Err(invalid(
                "Parcela marcada como incluída na referência que a publicação exclui.",
            ));
        }
    }
    let mut charged = BTreeSet::new();
    for &Charge { term, deduction } in charges {
        if !charged.insert(term.coverage_key.as_str()) {
            return Err(invalid(
                "A mesma cobertura não pode ser cobrada duas vezes no componente.",
            ));
        }
        context.pending_if(term.state == TermState::Pending, || {
            owner.premise(&format!("term:{}", term.coverage_key))
        });
        let item = items.get(term.coverage_key.as_str()).ok_or_else(|| {
            invalid(&format!(
                "A parcela {} {} não está no mapa de cobertura.",
                term.coverage_key,
                owner.possessive()
            ))
        })?;
        let coherent = match term.state {
            TermState::Declared => item.treatment == Treatment::Additional,
            TermState::NotApplicable => {
                matches!(item.treatment, Treatment::NotApplicable | Treatment::IncludedInReference)
            }
            TermState::Pending => item.treatment == Treatment::Pending,
        };
        if !coherent {
            return Err(invalid(&format!(
                "O tratamento da cobertura {} diverge do estado da parcela.",
                term.coverage_key
            )));
        }
        if term.state == TermState::Declared
            && !deduction
            && sources.iter().any(|source| {
                source.publication(&term.coverage_key) == Some(PublicationState::Included)
            })
        {
            return Err(invalid(&format!(
                "A parcela {} já está incluída na publicação e não é cobrada de novo.",
                term.coverage_key
            )));
        }
    }
    if let Some(orphan) = map.iter().find(|item| {
        item.treatment == Treatment::Additional && !charged.contains(item.key.as_str())
    }) {
        return Err(invalid(&format!(
            "O item adicional {} não corresponde a parcela cobrada.",
            orphan.key
        )));
    }
    Ok(())
}
