//! Fundamentação da quantificação do custo (NBR 14653-2, Tabelas 6/7): cada item é julgado sobre
//! todo o escopo da reprodução, e os graus por componente nunca se agregam por média, máximo,
//! ponderação ou mínimo.
//!
//! Recuperado de `aimob-privado@85cf6cf5` (`financial/cost/depreciation/framing.rs`) e conferido
//! contra a decisão canônica (#660, seção 7): III exige ao menos 7 pontos, custo direto III, BDI e
//! depreciação no mínimo II e laudo completo declarado; II exige ao menos 5, custo direto e BDI no
//! mínimo II; I exige ao menos 3 e todos no mínimo I. O nível proposto é declaração profissional,
//! não grau qualificado: `qualified` fica falso até haver qualificação científica.
use super::super::{Declaration, DeclarationState, Result, invalid, text, unique_evidence};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Perfil das regras aplicadas aos níveis propostos.
pub const PROFILE: &str = "nbr14653-part2-cost-table6-7-candidate:1.0.0";

/// Estado do julgamento de um item: pendente, não atendido, não aplicável e declarado são
/// distintos, e só o declarado leva nível.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ItemState {
    Pending,
    NotMet,
    NotApplicable,
    Declared,
}

/// Julgamento profissional de um item da Tabela 6 sobre os componentes que ele cobre.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ItemReview {
    /// 1 = custo direto, 2 = BDI e indiretos, 3 = depreciação.
    pub item: u8,
    pub state: ItemState,
    #[serde(default)]
    pub proposed_grade: Option<u8>,
    pub component_ids: Vec<String>,
    pub statement: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub evidence_ids: Vec<String>,
}

/// Os três itens da Tabela 6, o laudo completo e a revisão do não enquadramento.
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
    DirectCost,
    BdiIndirects,
    Depreciation,
}

/// Item avaliado: os pontos declarados só existem quando o julgamento cobre todo o escopo.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ItemAssessment {
    pub item: u8,
    pub topic: Topic,
    pub state: ItemState,
    pub proposed_grade: Option<u8>,
    pub declared_points: Option<u8>,
    pub scope_complete: bool,
    pub component_ids: Vec<String>,
    pub statement: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub evidence_ids: Vec<String>,
}

/// Situação global da Tabela 7.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FramingState {
    /// Item pendente, escopo parcial ou reedição indisponível: não há grau global.
    Pending,
    /// Item declarado não aplicável sem regra de enquadramento que o sustente.
    UnsupportedNotApplicable,
    /// Requisitos não alcançados: segue para não enquadramento com revisão profissional.
    NotEnquadradoCandidate,
    DeclaredCandidate,
}

/// Grau candidato pelas regras da Tabela 7.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub enum CandidateGrade {
    #[serde(rename = "I")]
    One,
    #[serde(rename = "II")]
    Two,
    #[serde(rename = "III")]
    Three,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Table7 {
    pub state: FramingState,
    pub candidate_grade: Option<CandidateGrade>,
    pub declared_total_points: Option<u16>,
    pub complete_report_declared: bool,
    pub non_framing_review: Declaration,
}

/// Fundamentação proposta; nunca qualificada por declaração, memória ou fórmula.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Assessment {
    pub profile: String,
    pub scope_component_ids: Vec<String>,
    pub scope_complete: bool,
    pub qualified: bool,
    pub items: Vec<ItemAssessment>,
    pub table7: Table7,
}

fn topic(item: u8) -> Topic {
    match item {
        1 => Topic::DirectCost,
        2 => Topic::BdiIndirects,
        _ => Topic::Depreciation,
    }
}

/// Grau pelas regras globais, a partir dos três níveis declarados sobre todo o escopo.
fn grade(grades: [u8; 3], complete_report: bool) -> Option<CandidateGrade> {
    let points: u16 = grades.iter().map(|grade| u16::from(*grade)).sum();
    let [direct, bdi, depreciation] = grades;
    if points >= 7 && direct == 3 && bdi >= 2 && depreciation >= 2 && complete_report {
        Some(CandidateGrade::Three)
    } else if points >= 5 && direct >= 2 && bdi >= 2 {
        Some(CandidateGrade::Two)
    } else if points >= 3 && grades.iter().all(|grade| *grade >= 1) {
        Some(CandidateGrade::One)
    } else {
        None
    }
}

/// Avalia os itens sobre o escopo `scope` (todos os componentes da reprodução).
pub fn assess(
    review: &FoundationReview,
    scope: &[String],
    numeric_complete: bool,
) -> Result<Assessment> {
    review.complete_report.validate()?;
    review.non_framing_review.validate()?;
    if review.items.len() != 3 {
        return Err(invalid("As Tabelas 6/7 exigem os três itens julgados."));
    }
    let expected: BTreeSet<_> = scope.iter().collect();
    let mut seen = BTreeSet::new();
    let mut grades = [None; 3];
    let mut items = Vec::with_capacity(3);
    let mut pending = !numeric_complete;
    let mut not_met = false;
    let mut not_applicable = false;
    for item in &review.items {
        if !(1..=3).contains(&item.item) || !seen.insert(item.item) {
            return Err(invalid("Os itens da Tabela 6 são 1, 2 e 3, sem repetição."));
        }
        text(&item.statement, "Cada item da Tabela 6 exige o motivo do julgamento.")?;
        unique_evidence(&item.evidence_ids)?;
        let covered: BTreeSet<_> = item.component_ids.iter().collect();
        if covered.len() != item.component_ids.len() || !covered.is_subset(&expected) {
            return Err(invalid("O item julgado repete componente ou aponta fora da reprodução."));
        }
        if (item.state == ItemState::Declared) != item.proposed_grade.is_some()
            || item.proposed_grade.is_some_and(|grade| !(1..=3).contains(&grade))
        {
            return Err(invalid(
                "Só o item declarado leva nível, de I a III; pendente, não atendido e não \
                 aplicável não recebem grau.",
            ));
        }
        let whole = covered == expected;
        pending |= !whole || item.state == ItemState::Pending;
        not_met |= item.state == ItemState::NotMet;
        not_applicable |= item.state == ItemState::NotApplicable;
        let declared_points = item.proposed_grade.filter(|_| whole);
        grades[usize::from(item.item - 1)] = declared_points;
        items.push(ItemAssessment {
            item: item.item,
            topic: topic(item.item),
            state: item.state,
            proposed_grade: item.proposed_grade,
            declared_points,
            scope_complete: whole,
            component_ids: item.component_ids.clone(),
            statement: item.statement.clone(),
            evidence_ids: item.evidence_ids.clone(),
        });
    }
    items.sort_by_key(|item| item.item);
    let complete_report = review.complete_report.state == DeclarationState::Declared;
    let declared = match grades {
        [Some(direct), Some(bdi), Some(depreciation)] => Some([direct, bdi, depreciation]),
        _ => None,
    };
    let open = pending || not_met || not_applicable;
    let candidate = declared.filter(|_| !open).and_then(|grades| grade(grades, complete_report));
    let state = if pending {
        FramingState::Pending
    } else if not_applicable {
        FramingState::UnsupportedNotApplicable
    } else if candidate.is_some() {
        FramingState::DeclaredCandidate
    } else {
        FramingState::NotEnquadradoCandidate
    };
    Ok(Assessment {
        profile: PROFILE.into(),
        scope_component_ids: scope.to_vec(),
        scope_complete: !pending,
        qualified: false,
        items,
        table7: Table7 {
            state,
            candidate_grade: candidate,
            declared_total_points: declared
                .filter(|_| !open)
                .map(|grades| grades.iter().map(|grade| u16::from(*grade)).sum()),
            complete_report_declared: complete_report,
            non_framing_review: review.non_framing_review.clone(),
        },
    })
}
