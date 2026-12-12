//! Fundamentação do método evolutivo (NBR 14653-2, Tabelas 10/11), julgada por conta própria:
//! valor do terreno, custo de reedição e fator de comercialização.
//!
//! Recuperado de `aimob-privado@85cf6cf5` (`financial/cost/evolutive/framing.rs`) e conferido
//! contra a decisão canônica (#660, seção 8): III exige ao menos 8 pontos, terreno e reedição III,
//! FC no mínimo II e laudo completo declarado; II exige ao menos 5, terreno e reedição no mínimo
//! II; I exige ao menos 3 e todos no mínimo I. Nenhum grau é herdado: o nível é proposto pelo
//! profissional, e o que excede o que a fonte sustenta não pontua. A regra dos 15% não é aplicada.
use super::super::depreciation::framing::{CandidateGrade, ItemState};
use super::super::{Declaration, DeclarationState, Result, invalid, text, unique_evidence};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Perfil das regras aplicadas aos níveis propostos.
pub const PROFILE: &str = "nbr14653-part2-evolutive-table10-11-candidate:1.0.0";

/// Julgamento profissional de um item da Tabela 10.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ItemReview {
    /// 1 = valor do terreno, 2 = custo de reedição, 3 = fator de comercialização.
    pub item: u8,
    pub state: ItemState,
    #[serde(default)]
    pub proposed_grade: Option<u8>,
    pub statement: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub evidence_ids: Vec<String>,
}

/// Os três itens da Tabela 10, o laudo completo e a revisão do não enquadramento.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FoundationReview {
    pub items: Vec<ItemReview>,
    pub complete_report: Declaration,
    pub non_framing_review: Declaration,
}

impl FoundationReview {
    pub(super) fn evidence_ids(&self) -> impl Iterator<Item = &String> {
        self.items
            .iter()
            .flat_map(|item| &item.evidence_ids)
            .chain(&self.complete_report.evidence_ids)
            .chain(&self.non_framing_review.evidence_ids)
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Topic {
    LandValue,
    ReeditionCost,
    CommercialFactor,
}

/// Item avaliado: só pontua o nível que a fonte do item sustenta.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ItemAssessment {
    pub item: u8,
    pub topic: Topic,
    pub state: ItemState,
    pub proposed_grade: Option<u8>,
    /// Maior nível que a fonte do item sustenta; ausente quando a fonte não tem grau.
    pub supported_grade: Option<u8>,
    pub declared_points: Option<u8>,
    pub statement: String,
}

/// Situação global da Tabela 11.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FramingState {
    /// Item pendente ou valor do cenário indisponível: não há grau global.
    Pending,
    /// Item declarado não aplicável sem regra de enquadramento que o sustente.
    UnsupportedNotApplicable,
    /// Nível proposto acima do que a fonte do item sustenta.
    ExceedsSources,
    /// Requisitos não alcançados: segue para não enquadramento com revisão profissional.
    NotEnquadradoCandidate,
    DeclaredCandidate,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Table11 {
    pub state: FramingState,
    pub candidate_grade: Option<CandidateGrade>,
    pub declared_total_points: Option<u16>,
    pub complete_report_declared: bool,
    pub non_framing_reviewed: bool,
}

/// Fundamentação proposta; nunca qualificada por declaração, memória ou fórmula.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Assessment {
    pub profile: String,
    pub qualified: bool,
    pub items: Vec<ItemAssessment>,
    pub table11: Table11,
}

fn topic(item: u8) -> Topic {
    match item {
        1 => Topic::LandValue,
        2 => Topic::ReeditionCost,
        _ => Topic::CommercialFactor,
    }
}

/// Grau pelas regras globais, a partir dos três níveis que pontuam.
fn grade(levels: [u8; 3], complete_report: bool) -> Option<CandidateGrade> {
    let points: u16 = levels.iter().map(|level| u16::from(*level)).sum();
    let [land, reedition, factor] = levels;
    if points >= 8 && land == 3 && reedition == 3 && factor >= 2 && complete_report {
        Some(CandidateGrade::Three)
    } else if points >= 5 && land >= 2 && reedition >= 2 {
        Some(CandidateGrade::Two)
    } else if points >= 3 && levels.iter().all(|level| *level >= 1) {
        Some(CandidateGrade::One)
    } else {
        None
    }
}

/// Avalia os três itens; `supported` é o maior nível que cada fonte sustenta.
pub fn assess(
    review: &FoundationReview,
    supported: [Option<u8>; 3],
    numeric_complete: bool,
) -> Result<Assessment> {
    review.complete_report.validate()?;
    review.non_framing_review.validate()?;
    if review.items.len() != 3 {
        return Err(invalid("As Tabelas 10/11 exigem os três itens julgados."));
    }
    let mut seen = BTreeSet::new();
    let mut points = [None; 3];
    let mut items = Vec::with_capacity(3);
    for item in &review.items {
        if !(1..=3).contains(&item.item) || !seen.insert(item.item) {
            return Err(invalid("Os itens da Tabela 10 são 1, 2 e 3, sem repetição."));
        }
        text(&item.statement, "Cada item da Tabela 10 exige o motivo do julgamento.")?;
        unique_evidence(&item.evidence_ids)?;
        if (item.state == ItemState::Declared) != item.proposed_grade.is_some()
            || item.proposed_grade.is_some_and(|grade| !(1..=3).contains(&grade))
        {
            return Err(invalid(
                "Só o item declarado leva nível, de I a III; pendente, não atendido e não \
                 aplicável não recebem grau.",
            ));
        }
        let index = usize::from(item.item - 1);
        let ceiling = supported[index];
        points[index] =
            item.proposed_grade.filter(|grade| ceiling.is_some_and(|ceiling| *grade <= ceiling));
        items.push(ItemAssessment {
            item: item.item,
            topic: topic(item.item),
            state: item.state,
            proposed_grade: item.proposed_grade,
            supported_grade: ceiling,
            declared_points: points[index],
            statement: item.statement.clone(),
        });
    }
    items.sort_by_key(|item| item.item);
    let any = |state: ItemState| items.iter().any(|item| item.state == state);
    let complete_report = review.complete_report.state == DeclarationState::Declared;
    let levels = match points {
        [Some(land), Some(reedition), Some(factor)] if numeric_complete => {
            Some([land, reedition, factor])
        }
        _ => None,
    };
    let candidate = levels.and_then(|levels| grade(levels, complete_report));
    let state = if !numeric_complete || any(ItemState::Pending) {
        FramingState::Pending
    } else if any(ItemState::NotApplicable) {
        FramingState::UnsupportedNotApplicable
    } else if items.iter().any(|item| item.proposed_grade != item.declared_points) {
        FramingState::ExceedsSources
    } else if candidate.is_some() {
        FramingState::DeclaredCandidate
    } else {
        FramingState::NotEnquadradoCandidate
    };
    Ok(Assessment {
        profile: PROFILE.into(),
        qualified: false,
        items,
        table11: Table11 {
            state,
            candidate_grade: candidate,
            declared_total_points: levels
                .map(|levels| levels.iter().map(|level| u16::from(*level)).sum()),
            complete_report_declared: complete_report,
            non_framing_reviewed: review.non_framing_review.state == DeclarationState::Declared,
        },
    })
}
