//! Método evolutivo (C3, `urban-cost-evolutive@1.0.0`): VI = (VT + CB) × FC.
//!
//! Recuperado de `aimob-privado@85cf6cf5` (`financial/cost/evolutive.rs`) e conferido contra a
//! decisão canônica (#660, seções 3, 6, 7, 8 e 9). CB é o custo de reedição que
//! [`super::depreciation`] calcula sobre as benfeitorias da mesma revisão selada, ou sobre uma
//! composição própria do cenário; nunca a reprodução R nem um escalar avulso. VT vem de uma fonte
//! de terreno identificada ([`land`]) e FC declara sua natureza ([`factor`]).
//!
//! A conta é feita uma vez, sem arredondamento intermediário. Premissa pendente, terreno
//! incompatível ou data-base não conciliada deixam o valor indisponível, sem 0 nem FC = 1
//! imputados. Os cenários são comparados ao primeiro, sem média nem probabilidade, e o valor
//! escolhido é sempre o calculado. Nada aqui qualifica fontes ou grau: a adoção é sempre recusada.
pub mod factor;
pub mod framing;
pub mod land;

pub use factor::{CommercialFactor, FactorNature, FactorStudy};
pub use land::{AdoptedDecision, ExternalReport, Land, LandMethod, LandOrigin};

use super::depreciation::{CandidateGrade, Depreciation, Reedition, Refusal as ReeditionRefusal};
use super::{Composition, Currency, Declaration, Price, Result, invalid, text};
use crate::canonical::canonical_hash;
use crate::financial::amount::Amount;
use crate::financial::citation::{Citation, cited_by, within};
use crate::financial::decimal::{self, Contract};
use framing::{FoundationReview, FramingState};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// Máximo de fontes de terreno e de cenários do caso.
pub const MAX_LANDS: usize = 100;
pub const MAX_SCENARIOS: usize = 100;

fn protocol() -> Value {
    serde_json::from_str(include_str!("../../../../../protocols/urban-cost-evolutive/1.0.0.json"))
        .expect("bundled cost evolutive protocol")
}

/// Versão e hash canônico do contrato do evolutivo.
pub fn contract() -> Contract {
    Contract {
        version: "1.0.0".into(),
        sha256: canonical_hash(&protocol()).expect("finite cost evolutive protocol"),
    }
}

/// O avaliando que o terreno e as benfeitorias devem compor.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Target {
    pub property_identification: Declaration,
    pub evaluated_right: Declaration,
    /// Área do terreno do avaliando, em m².
    pub area: Price,
    pub condition: Declaration,
    pub purpose: Declaration,
}

impl Target {
    fn declarations(&self) -> [(&'static str, &Declaration); 4] {
        [
            ("propertyIdentification", &self.property_identification),
            ("evaluatedRight", &self.evaluated_right),
            ("condition", &self.condition),
            ("purpose", &self.purpose),
        ]
    }

    fn examine(&self, premises: &mut Premises) -> Result<()> {
        for (name, declaration) in self.declarations() {
            declaration.validate()?;
            premises.require(declaration, || format!("target:{name}"));
        }
        match self.area.amount("A área do avaliando")? {
            Some(area) if area == Decimal::ZERO => {
                return Err(invalid("A área do avaliando deve ser positiva."));
            }
            Some(_) => {}
            None => premises.pending("target:area".into()),
        }
        Ok(())
    }
}

/// Benfeitorias do cenário: as do caso ou uma composição com depreciação próprias.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Improvements {
    Case,
    Own { composition: Box<Composition>, depreciation: Box<Depreciation> },
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Scenario {
    pub id: String,
    pub name: String,
    pub justification: String,
    pub land_id: String,
    pub improvements: Improvements,
    pub commercial_factor: CommercialFactor,
    pub foundation: FoundationReview,
}

/// Escolha justificada de um cenário calculado; não há campo de valor livre.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Choice {
    pub scenario_id: String,
    pub justification: String,
    pub professional_name: String,
    pub professional_registration: String,
}

/// Declaração do evolutivo no documento do caso; o primeiro cenário é a referência.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Evolutive {
    pub target: Target,
    pub lands: Vec<Land>,
    pub scenarios: Vec<Scenario>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub choice: Option<Choice>,
}

/// Motivos que impedem apresentar o valor do cenário como adotável.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Refusal {
    ContractNotQualified,
    SourcesNotQualified,
    PendingPremises,
    LandMismatch,
    LandDateNotReconciled,
    LandNotDocumented,
    LandUnavailable,
    /// A reprodução que a reedição deprecia foi recusada.
    ReeditionRefused,
    ReeditionUnavailable,
    FactorUnavailable,
    /// As Tabelas 10/11 não chegam a um grau candidato.
    FoundationNotEstablished,
    NonFramingNotReviewed,
}

/// Premissa que o cenário muda em relação ao primeiro.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ChangedPremise {
    Land,
    Reproduction,
    Depreciation,
    CommercialFactor,
}

/// Pendências e recusas reunidas enquanto o cenário é examinado.
#[derive(Default)]
pub(super) struct Premises {
    pending: Vec<String>,
    refusals: Vec<Refusal>,
}

impl Premises {
    fn pending(&mut self, premise: String) {
        self.pending.push(premise);
    }

    fn require(&mut self, declaration: &Declaration, premise: impl FnOnce() -> String) {
        if declaration.pending() {
            self.pending(premise());
        }
    }

    fn refuse(&mut self, refusal: Refusal) {
        if !self.refusals.contains(&refusal) {
            self.refusals.push(refusal);
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScenarioResult {
    pub id: String,
    pub name: String,
    pub justification: String,
    pub land_id: String,
    pub land_designation: String,
    /// VT na data-base do caso.
    pub land_value: Option<Amount>,
    /// CB das benfeitorias do cenário.
    pub reedition_value: Option<Amount>,
    pub commercial_factor: Option<String>,
    pub factor_nature: FactorNature,
    /// VT + CB, sem arredondamento.
    pub base: Option<Amount>,
    /// Base em duas casas menos VT e CB apresentados em duas casas.
    pub base_rounding_adjustment: Option<String>,
    /// VI = (VT + CB) × FC.
    pub value: Option<Amount>,
    /// Premissas que mudam em relação ao primeiro cenário; vazio no próprio primeiro.
    pub changed_premises: Vec<ChangedPremise>,
    pub difference_from_reference: Option<Amount>,
    pub foundation: framing::Assessment,
    pub pending_premises: Vec<String>,
    pub refusals: Vec<Refusal>,
    /// Fonte do terreno, fator, benfeitorias e custo de reedição, na forma dos contratos.
    pub memory: Value,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AdoptionRefusal {
    ContractNotQualified,
    NoChoice,
    ChosenScenarioRefused,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Adoption {
    pub choice: Option<Choice>,
    /// Valor calculado do cenário escolhido, quando disponível.
    pub chosen_value: Option<Amount>,
    pub chosen_scenario_refusals: Vec<Refusal>,
    pub refusals: Vec<AdoptionRefusal>,
    pub adoption_eligible: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Analysis {
    pub contract: Contract,
    pub arithmetic: Contract,
    pub currency: Currency,
    pub base_date: String,
    /// Hash canônico da declaração e das benfeitorias do caso que ela usa.
    pub input_hash: String,
    /// Avaliando declarado, na forma do contrato.
    pub target: Value,
    pub scenarios: Vec<ScenarioResult>,
    pub adoption: Adoption,
}

/// Benfeitorias do caso, declaradas fora do evolutivo na mesma revisão.
#[derive(Clone, Copy, Serialize)]
pub struct CaseImprovements<'a> {
    pub composition: &'a Composition,
    pub depreciation: &'a Depreciation,
}

/// Parcelas usadas na conta; qualquer ausência deixa base e valor indisponíveis.
struct Parts {
    land: Option<Decimal>,
    reedition: Option<Decimal>,
    factor: Option<Decimal>,
}

impl Parts {
    fn base(&self) -> Result<Option<Decimal>> {
        match (self.land, self.reedition) {
            (Some(land), Some(reedition)) => decimal::add(land, reedition).map(Some),
            _ => Ok(None),
        }
    }

    /// Conciliação das duas casas; nunca altera a base autoritativa.
    fn rounding_adjustment(&self) -> Result<Option<String>> {
        let (Some(land), Some(reedition), Some(base)) = (self.land, self.reedition, self.base()?)
        else {
            return Ok(None);
        };
        let shown = |value| decimal::money2(value).and_then(|text| decimal::parse(&text));
        let rest = decimal::sub(shown(base)?, shown(land)?)?;
        decimal::money2(decimal::sub(rest, shown(reedition)?)?).map(Some)
    }

    fn value(&self) -> Result<Option<Decimal>> {
        match (self.base()?, self.factor) {
            (Some(base), Some(factor)) => decimal::mul(base, factor).map(Some),
            _ => Ok(None),
        }
    }
}

fn amount(value: Option<Decimal>) -> Result<Option<Amount>> {
    value.map(Amount::of).transpose()
}

fn level(grade: CandidateGrade) -> u8 {
    match grade {
        CandidateGrade::One => 1,
        CandidateGrade::Two => 2,
        CandidateGrade::Three => 3,
    }
}

impl Scenario {
    fn improvements<'a>(
        &'a self,
        case: Option<CaseImprovements<'a>>,
        base_date: &str,
    ) -> Result<CaseImprovements<'a>> {
        match &self.improvements {
            Improvements::Case => case.ok_or_else(|| {
                invalid(
                    "O cenário usa as benfeitorias do caso; declare a composição e a depreciação.",
                )
            }),
            Improvements::Own { composition, depreciation } => {
                if composition.base_date != base_date {
                    return Err(invalid(
                        "A composição própria do cenário deve ter a data-base do caso.",
                    ));
                }
                Ok(CaseImprovements { composition, depreciation })
            }
        }
    }

    /// Premissas que mudam em relação ao cenário de referência.
    fn changes(
        &self,
        reference: &Scenario,
        case: Option<CaseImprovements<'_>>,
        base_date: &str,
    ) -> Result<Vec<ChangedPremise>> {
        let (own, theirs) =
            (self.improvements(case, base_date)?, reference.improvements(case, base_date)?);
        Ok([
            (self.land_id != reference.land_id, ChangedPremise::Land),
            (own.composition != theirs.composition, ChangedPremise::Reproduction),
            (own.depreciation != theirs.depreciation, ChangedPremise::Depreciation),
            (
                self.commercial_factor != reference.commercial_factor,
                ChangedPremise::CommercialFactor,
            ),
        ]
        .into_iter()
        .filter_map(|(changed, premise)| changed.then_some(premise))
        .collect())
    }
}

/// CB do cenário e as recusas da própria reedição que o evolutivo carrega.
fn reedit(improvements: CaseImprovements<'_>, premises: &mut Premises) -> Result<Reedition> {
    let reedition = improvements.depreciation.reedit(improvements.composition)?;
    for premise in &reedition.pending_premises {
        premises.pending(format!("reedition:{premise}"));
    }
    if reedition.refusals.iter().any(|refusal| {
        !matches!(
            refusal,
            ReeditionRefusal::ContractNotQualified
                | ReeditionRefusal::SourcesNotQualified
                | ReeditionRefusal::PendingPremises
                | ReeditionRefusal::ReeditionUnavailable
        )
    }) {
        premises.refuse(Refusal::ReeditionRefused);
    }
    if reedition.total.is_none() {
        premises.refuse(Refusal::ReeditionUnavailable);
    }
    Ok(reedition)
}

impl Evolutive {
    /// Todas as evidências citadas e a declaração que as cita, para que o núcleo confira que
    /// são do próprio caso. O que o cenário declara leva o id dele à frente.
    pub fn citations(&self) -> impl Iterator<Item = Citation<'_>> {
        let target = self
            .target
            .declarations()
            .into_iter()
            .flat_map(|(name, item)| cited_by(format!("target:{name}"), &item.evidence_ids));
        let lands = self
            .lands
            .iter()
            .flat_map(|land| cited_by(format!("land:{}", land.id), land.evidence_ids()));
        let scenarios = self.scenarios.iter().flat_map(|scenario| {
            let own: Box<dyn Iterator<Item = Citation<'_>>> = match &scenario.improvements {
                Improvements::Case => Box::new(std::iter::empty()),
                Improvements::Own { composition, depreciation } => {
                    Box::new(composition.citations().chain(depreciation.citations()))
                }
            };
            let declared = own
                .chain(cited_by("commercialFactor", scenario.commercial_factor.evidence_ids()))
                .chain(cited_by("foundation", scenario.foundation.evidence_ids()));
            within(format!("scenario:{}", scenario.id), declared)
        });
        target.chain(lands).chain(scenarios)
    }

    fn lands(&self) -> Result<BTreeMap<&str, &Land>> {
        if self.lands.is_empty() || self.lands.len() > MAX_LANDS {
            return Err(invalid("O evolutivo exige de 1 a 100 fontes de terreno."));
        }
        let mut lands = BTreeMap::new();
        for land in &self.lands {
            if lands.insert(land.id.as_str(), land).is_some() {
                return Err(invalid("Fonte de terreno repetida no caso."));
            }
        }
        Ok(lands)
    }

    /// Calcula todos os cenários e avalia a escolha; recusa em vez de imputar.
    pub fn analyze(&self, base_date: &str, case: Option<CaseImprovements<'_>>) -> Result<Analysis> {
        let lands = self.lands()?;
        for land in lands.values() {
            land.examine(base_date, &mut Premises::default())?;
        }
        let Some(reference) = self.scenarios.first() else {
            return Err(invalid("O evolutivo exige ao menos um cenário."));
        };
        if self.scenarios.len() > MAX_SCENARIOS {
            return Err(invalid("Declare no máximo 100 cenários do evolutivo."));
        }
        let mut scenarios: Vec<ScenarioResult> = Vec::with_capacity(self.scenarios.len());
        let mut reference_value = None;
        for scenario in &self.scenarios {
            if scenarios.iter().any(|other| other.id == scenario.id) {
                return Err(invalid("Cenário do evolutivo repetido."));
            }
            let land = *lands
                .get(scenario.land_id.as_str())
                .ok_or_else(|| invalid("O cenário aponta uma fonte de terreno ausente."))?;
            let (mut result, value) = self.compute(scenario, land, base_date, case)?;
            if scenarios.is_empty() {
                reference_value = value;
            } else {
                result.changed_premises = scenario.changes(reference, case, base_date)?;
                if result.changed_premises.is_empty() {
                    return Err(invalid(
                        "O cenário repete as premissas do primeiro; mude ao menos uma.",
                    ));
                }
                result.difference_from_reference = match (value, reference_value) {
                    (Some(value), Some(reference)) => {
                        amount(Some(decimal::sub(value, reference)?))?
                    }
                    _ => None,
                };
            }
            scenarios.push(result);
        }
        let adoption = self.adoption(&scenarios)?;
        let uses_case =
            self.scenarios.iter().any(|item| matches!(item.improvements, Improvements::Case));
        let input = json!({
            "evolutive": self,
            "baseDate": base_date,
            "improvements": case.filter(|_| uses_case),
        });
        Ok(Analysis {
            contract: contract(),
            arithmetic: decimal::contract(),
            currency: Currency::Brl,
            base_date: base_date.into(),
            input_hash: canonical_hash(&input)
                .map_err(|_| invalid("Entrada do evolutivo não canonicalizável."))?,
            target: json!(self.target),
            scenarios,
            adoption,
        })
    }

    fn compute(
        &self,
        scenario: &Scenario,
        land: &Land,
        base_date: &str,
        case: Option<CaseImprovements<'_>>,
    ) -> Result<(ScenarioResult, Option<Decimal>)> {
        for value in [&scenario.id, &scenario.name, &scenario.justification] {
            text(value, "O cenário exige identificador, nome e justificativa.")?;
        }
        let mut premises = Premises::default();
        self.target.examine(&mut premises)?;
        let basis = land.examine(base_date, &mut premises)?;
        let improvements = scenario.improvements(case, base_date)?;
        let reedition = reedit(improvements, &mut premises)?;
        let parts = Parts {
            land: basis.value,
            reedition: reedition
                .total
                .as_ref()
                .map(|total| decimal::parse(&total.exact))
                .transpose()?,
            factor: scenario.commercial_factor.examine(base_date, &mut premises)?,
        };
        let value = parts.value()?;
        let foundation = framing::assess(
            &scenario.foundation,
            [
                basis.grade,
                reedition.foundation.table7.candidate_grade.map(level),
                Some(scenario.commercial_factor.nature.supported_grade()),
            ],
            value.is_some(),
        )?;
        match foundation.table11.state {
            FramingState::DeclaredCandidate => {}
            FramingState::NotEnquadradoCandidate => {
                if !foundation.table11.non_framing_reviewed {
                    premises.refuse(Refusal::NonFramingNotReviewed);
                }
            }
            _ => premises.refuse(Refusal::FoundationNotEstablished),
        }
        if !premises.pending.is_empty() {
            premises.refuse(Refusal::PendingPremises);
        }
        let mut refusals = vec![Refusal::ContractNotQualified, Refusal::SourcesNotQualified];
        refusals.append(&mut premises.refusals);
        let result = ScenarioResult {
            id: scenario.id.clone(),
            name: scenario.name.clone(),
            justification: scenario.justification.clone(),
            land_id: land.id.clone(),
            land_designation: land.designation.clone(),
            land_value: amount(parts.land)?,
            reedition_value: amount(parts.reedition)?,
            commercial_factor: parts.factor.map(|factor| factor.to_string()),
            factor_nature: scenario.commercial_factor.nature,
            base: amount(parts.base()?)?,
            base_rounding_adjustment: parts.rounding_adjustment()?,
            value: amount(value)?,
            changed_premises: Vec::new(),
            difference_from_reference: None,
            foundation,
            pending_premises: premises.pending,
            refusals,
            memory: json!({
                "land": land,
                "commercialFactor": scenario.commercial_factor,
                "improvements": improvements,
                "reedition": reedition,
            }),
        };
        Ok((result, value))
    }

    fn adoption(&self, scenarios: &[ScenarioResult]) -> Result<Adoption> {
        let mut refusals = vec![AdoptionRefusal::ContractNotQualified];
        let chosen = match &self.choice {
            None => {
                refusals.push(AdoptionRefusal::NoChoice);
                None
            }
            Some(choice) => {
                for value in [
                    &choice.justification,
                    &choice.professional_name,
                    &choice.professional_registration,
                ] {
                    text(value, "A escolha exige justificativa, responsável técnico e registro.")?;
                }
                let scenario = scenarios
                    .iter()
                    .find(|scenario| scenario.id == choice.scenario_id)
                    .ok_or_else(|| invalid("A escolha aponta um cenário ausente."))?;
                if !scenario.refusals.is_empty() {
                    refusals.push(AdoptionRefusal::ChosenScenarioRefused);
                }
                Some(scenario)
            }
        };
        Ok(Adoption {
            choice: self.choice.clone(),
            chosen_value: chosen.and_then(|scenario| scenario.value.clone()),
            chosen_scenario_refusals: chosen
                .map(|scenario| scenario.refusals.clone())
                .unwrap_or_default(),
            adoption_eligible: refusals.is_empty(),
            refusals,
        })
    }
}
