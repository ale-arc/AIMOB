//! Fonte do valor do terreno (VT): decisão adotada no próprio AIMOB ou laudo externo documentado.
//!
//! Recuperado de `aimob-privado@85cf6cf5` (`financial/cost/evolutive/land.rs`) e conferido contra
//! a decisão canônica (#660, seções 3 e 6). A publicação versionada do runtime antigo virou
//! declaração do documento do caso, selada com a revisão. Uma origem nunca é apresentada como a
//! outra, a compatibilidade com o avaliando é julgada em seis dimensões, e valor de outra
//! data-base só entra com o procedimento de atualização declarado: o motor não atualiza nada.
use super::super::{Declaration, Price, Result, invalid, nonnegative, text, unique_evidence};
use super::{Premises, Refusal};
use crate::factors::source_contract;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Fatos congelados de uma decisão selada do AIMOB; o núcleo os confere com o registro.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdoptedDecision {
    pub appraisal_id: String,
    pub appraisal_title: String,
    pub decision_id: String,
    pub decision_hash: String,
    pub execution_id: String,
    pub result_hash: String,
    pub snapshot_hash: String,
    pub subject_id: String,
    pub subject_designation: String,
    pub base_date: String,
    /// Valor total adotado, em R$.
    pub value: String,
    /// Grau do enquadramento aceito na decisão, quando houver.
    #[serde(default)]
    pub foundation_grade: Option<u8>,
    pub professional_name: String,
    pub professional_registration: String,
}

/// Método do laudo externo; o involutivo exige a impossibilidade do comparativo.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum LandMethod {
    MarketComparison,
    Involutive,
}

/// Laudo externo do terreno, documentado por evidências do próprio caso.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExternalReport {
    pub title: String,
    pub method: LandMethod,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub comparative_impossibility: Option<Declaration>,
    pub author: String,
    pub credential: String,
    pub base_date: String,
    /// Área avaliada, em m².
    pub area: Price,
    /// Valor total do terreno, em R$.
    pub amount: Price,
    #[serde(default)]
    pub foundation_grade: Option<u8>,
    pub limitations: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub evidence_ids: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum LandOrigin {
    Internal { decision: Box<AdoptedDecision> },
    External { report: Box<ExternalReport> },
}

/// Dimensão comparada entre o terreno avaliado e o avaliando do caso.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum CompatibilityDimension {
    PropertyIdentity,
    Right,
    Area,
    Condition,
    Purpose,
    EconomicNature,
}

impl CompatibilityDimension {
    const COUNT: usize = 6;

    fn key(self) -> &'static str {
        match self {
            Self::PropertyIdentity => "property_identity",
            Self::Right => "right",
            Self::Area => "area",
            Self::Condition => "condition",
            Self::Purpose => "purpose",
            Self::EconomicNature => "economic_nature",
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CompatibilityState {
    Compatible,
    Mismatch,
    Pending,
}

/// Julgamento de uma dimensão; igualdade de texto ou número não o substitui.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CompatibilityCheck {
    pub dimension: CompatibilityDimension,
    pub state: CompatibilityState,
    pub statement: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub evidence_ids: Vec<String>,
}

/// Atualização declarada para a data-base do caso, com o valor que o procedimento produziu.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DateUpdate {
    /// Índice ou pesquisa que sustenta a atualização.
    pub index_or_research: String,
    pub period: String,
    pub formula: String,
    pub limits: String,
    pub updated_value: Price,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub evidence_ids: Vec<String>,
}

/// Fonte de terreno identificada do caso.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Land {
    pub id: String,
    pub designation: String,
    pub origin: LandOrigin,
    pub compatibility: Vec<CompatibilityCheck>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub update: Option<DateUpdate>,
}

/// O que a fonte oferece ao cenário: VT quando utilizável e o grau que ela sustenta.
pub(super) struct Basis {
    pub value: Option<Decimal>,
    pub grade: Option<u8>,
}

fn seal(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
}

fn valid_grade(grade: Option<u8>) -> Result<Option<u8>> {
    if grade.is_some_and(|grade| !(1..=3).contains(&grade)) {
        return Err(invalid("O grau da fonte do terreno vai de I a III."));
    }
    Ok(grade)
}

impl AdoptedDecision {
    fn examine(&self) -> Result<(Option<Decimal>, Option<u8>)> {
        for value in [
            &self.appraisal_id,
            &self.appraisal_title,
            &self.decision_id,
            &self.execution_id,
            &self.subject_id,
            &self.subject_designation,
            &self.professional_name,
            &self.professional_registration,
        ] {
            text(value, "A decisão do terreno exige todas as suas identidades.")?;
        }
        if ![&self.decision_hash, &self.result_hash, &self.snapshot_hash]
            .into_iter()
            .all(|value| seal(value))
        {
            return Err(invalid("A decisão do terreno exige os selos do registro adotado."));
        }
        Ok((
            Some(nonnegative(&self.value, "O valor do terreno")?),
            valid_grade(self.foundation_grade)?,
        ))
    }
}

impl ExternalReport {
    fn examine(
        &self,
        land: &str,
        premises: &mut Premises,
    ) -> Result<(Option<Decimal>, Option<u8>)> {
        for value in [&self.title, &self.author, &self.credential, &self.limitations] {
            text(
                value,
                "O laudo externo do terreno exige título, autor, credencial e limitações.",
            )?;
        }
        unique_evidence(&self.evidence_ids)?;
        match (self.method, &self.comparative_impossibility) {
            (LandMethod::MarketComparison, None) => {}
            (LandMethod::MarketComparison, Some(_)) => {
                return Err(invalid(
                    "A impossibilidade do comparativo só se declara no terreno pelo involutivo.",
                ));
            }
            (LandMethod::Involutive, None) => {
                return Err(invalid(
                    "O terreno pelo involutivo exige demonstrar a impossibilidade do comparativo.",
                ));
            }
            (LandMethod::Involutive, Some(declaration)) => {
                declaration.validate()?;
                premises.require(declaration, || format!("land:{land}:comparativeImpossibility"));
            }
        }
        match self.area.amount("A área do terreno")? {
            Some(area) if area == Decimal::ZERO => {
                return Err(invalid("A área do terreno deve ser positiva."));
            }
            Some(_) => {}
            None => premises.pending(format!("land:{land}:area")),
        }
        if self.evidence_ids.is_empty() {
            premises.refuse(Refusal::LandNotDocumented);
        }
        let amount = self.amount.amount("O valor do terreno")?;
        if amount.is_none() {
            premises.pending(format!("land:{land}:amount"));
        }
        Ok((amount, valid_grade(self.foundation_grade)?))
    }
}

impl Land {
    pub(super) fn evidence_ids(&self) -> impl Iterator<Item = &String> {
        let report = match &self.origin {
            LandOrigin::Internal { .. } => None,
            LandOrigin::External { report } => Some(report),
        };
        report
            .into_iter()
            .flat_map(|report| {
                report.evidence_ids.iter().chain(
                    report.comparative_impossibility.iter().flat_map(|item| &item.evidence_ids),
                )
            })
            .chain(self.compatibility.iter().flat_map(|check| &check.evidence_ids))
            .chain(self.update.iter().flat_map(|update| &update.evidence_ids))
    }

    /// Confere a fonte e devolve o VT na data-base do caso, ou a recusa que o torna indisponível.
    pub(super) fn examine(&self, base_date: &str, premises: &mut Premises) -> Result<Basis> {
        text(&self.id, "A fonte de terreno exige identificador.")?;
        text(&self.designation, "A fonte de terreno exige designação.")?;
        let (source_date, (amount, grade)) = match &self.origin {
            LandOrigin::Internal { decision } => (&decision.base_date, decision.examine()?),
            LandOrigin::External { report } => {
                (&report.base_date, report.examine(&self.id, premises)?)
            }
        };
        source_contract::date(source_date)?;
        let compatible = self.compatible(premises)?;
        let value = self.reconcile(amount, source_date == base_date, premises)?;
        let value = value.filter(|_| compatible);
        if value.is_none() {
            premises.refuse(Refusal::LandUnavailable);
        }
        Ok(Basis { value, grade })
    }

    fn compatible(&self, premises: &mut Premises) -> Result<bool> {
        let mut seen = BTreeSet::new();
        let mut compatible = true;
        for check in &self.compatibility {
            text(&check.statement, "Cada dimensão de compatibilidade exige o motivo.")?;
            unique_evidence(&check.evidence_ids)?;
            seen.insert(check.dimension);
            match check.state {
                CompatibilityState::Compatible => {}
                CompatibilityState::Mismatch => {
                    compatible = false;
                    premises.refuse(Refusal::LandMismatch);
                }
                CompatibilityState::Pending => premises.pending(format!(
                    "land:{}:compatibility:{}",
                    self.id,
                    check.dimension.key()
                )),
            }
        }
        if seen.len() != CompatibilityDimension::COUNT
            || self.compatibility.len() != CompatibilityDimension::COUNT
        {
            return Err(invalid(
                "A compatibilidade do terreno julga as seis dimensões, uma vez cada.",
            ));
        }
        Ok(compatible)
    }

    /// Valor na data-base do caso: o próprio, ou o que a atualização declarada produziu.
    fn reconcile(
        &self,
        amount: Option<Decimal>,
        same_date: bool,
        premises: &mut Premises,
    ) -> Result<Option<Decimal>> {
        match (&self.update, same_date) {
            (None, true) => Ok(amount),
            (None, false) => {
                premises.refuse(Refusal::LandDateNotReconciled);
                Ok(None)
            }
            (Some(_), true) => Err(invalid(
                "O terreno já está na data-base do caso; não há atualização a declarar.",
            )),
            (Some(update), false) => {
                for value in
                    [&update.index_or_research, &update.period, &update.formula, &update.limits]
                {
                    text(
                        value,
                        "A atualização do terreno exige índice ou pesquisa, período, fórmula e \
                         limites.",
                    )?;
                }
                unique_evidence(&update.evidence_ids)?;
                let updated = update.updated_value.amount("O valor atualizado do terreno")?;
                if updated.is_none() {
                    premises.pending(format!("land:{}:update", self.id));
                }
                Ok(amount.and(updated))
            }
        }
    }
}
