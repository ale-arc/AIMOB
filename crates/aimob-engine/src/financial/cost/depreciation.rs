//! Depreciação e base de reedição das benfeitorias (C2, `urban-cost-depreciation@1.0.0`).
//!
//! Recuperado de `aimob-privado@85cf6cf5` (`financial/cost/depreciation.rs`) e conferido contra a
//! decisão canônica (#660, seções 5, 7 e 9). Cada tratamento cobre um componente ou um grupo
//! tecnicamente homogêneo da reprodução, e os tratamentos particionam toda a reprodução: nenhum
//! componente fica sem depreciação nem recebe duas.
//!
//! - Por coeficiente documentado: VR explícito com 0≤VR≤R, D=R−VR, taxa de perda d ou
//!   coeficiente remanescente k com d=1−k, ambos em [0;1], P=D×d e CB=R−P.
//! - Analítica: a perda é o custo de orçamentos de recomposição do próprio caso, precificados nas
//!   fontes da composição, com mapa de serviços para o escopo danificado. Recomposição já incluída
//!   na reprodução é recusada como segunda dedução, o mesmo reparo não é deduzido duas vezes e a
//!   perda acima de R é recusada, nunca truncada. VR, D e taxa não se aplicam, e não viram zero.
//!
//! O que no runtime antigo era referência a execuções C1 congeladas (selos de entrada, resultado e
//! snapshot) é, na edição offline, a composição do próprio documento: R e os reparos saem da mesma
//! revisão selada. Premissa ou memória pendente deixa a perda e o CB indisponíveis, sem total
//! parcial. Nada aqui qualifica fontes, família ou grau, e a adoção é sempre recusada. Terreno não
//! é entrada nem é depreciado.
pub mod framing;

pub use framing::{Assessment, CandidateGrade, FoundationReview, FramingState};

use super::{
    Budget, ComponentReproduction, Composition, Currency, Declaration, DeclarationState, ItemRole,
    MAX_COMPONENTS, Price, PricedItem, Refusal as ReproductionRefusal, Result, invalid,
    nonnegative, text, total, unique_evidence,
};
use crate::financial::amount::Amount;
use crate::financial::citation::{Citation, cited_by};
use crate::financial::decimal::{self, Contract};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// Máximo de orçamentos de recomposição do caso.
pub const MAX_RECOMPOSITIONS: usize = 100;

fn protocol() -> Value {
    serde_json::from_str(include_str!(
        "../../../../../protocols/urban-cost-depreciation/1.0.0.json"
    ))
    .expect("bundled cost depreciation protocol")
}

/// Versão e hash canônico do contrato da depreciação.
pub fn contract() -> Contract {
    Contract {
        version: "1.0.0".into(),
        sha256: crate::canonical::canonical_hash(&protocol())
            .expect("finite cost depreciation protocol"),
    }
}

/// Unidade de idade e vida útil; não há curva automática de depreciação.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Unit {
    Years,
}

/// Idade ou vida útil: declarada com valor, não aplicável ao método ou pendente (nunca zero).
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(
    tag = "state",
    rename_all = "snake_case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum TechnicalDatum {
    Declared {
        value: String,
        unit: Unit,
        statement: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        evidence_ids: Vec<String>,
    },
    NotApplicable {
        statement: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        evidence_ids: Vec<String>,
    },
    Pending {
        statement: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        evidence_ids: Vec<String>,
    },
}

impl TechnicalDatum {
    fn evidence_ids(&self) -> &[String] {
        match self {
            Self::Declared { evidence_ids, .. }
            | Self::NotApplicable { evidence_ids, .. }
            | Self::Pending { evidence_ids, .. } => evidence_ids,
        }
    }

    /// Confere o dado e diz se está pendente.
    fn pending(&self) -> Result<bool> {
        let statement = match self {
            Self::Declared { value, statement, .. } => {
                nonnegative(value, "A idade ou a vida útil")?;
                statement
            }
            Self::NotApplicable { statement, .. } | Self::Pending { statement, .. } => statement,
        };
        text(statement, "Idade e vida útil exigem declaração.")?;
        unique_evidence(self.evidence_ids())?;
        Ok(matches!(self, Self::Pending { .. }))
    }
}

/// Memória técnica do tratamento; o que não se aplica ao método é declarado não aplicável.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Memory {
    /// Homogeneidade técnica do grupo; obrigatória (declarada ou pendente) em grupo.
    pub homogeneity: Declaration,
    pub cause: Declaration,
    pub inspection: Declaration,
    pub age: TechnicalDatum,
    pub useful_life: TechnicalDatum,
    pub condition: Declaration,
    pub hypotheses: Declaration,
    pub basis: Declaration,
}

impl Memory {
    fn evidence_ids(&self) -> impl Iterator<Item = &String> {
        [
            &self.homogeneity,
            &self.cause,
            &self.inspection,
            &self.condition,
            &self.hypotheses,
            &self.basis,
        ]
        .into_iter()
        .flat_map(|declaration| &declaration.evidence_ids)
        .chain(self.age.evidence_ids())
        .chain(self.useful_life.evidence_ids())
    }

    /// Confere a memória e diz se está completa; cada pendência vira premissa pendente.
    fn complete(&self, treatment: &str, members: usize, pending: &mut Vec<String>) -> Result<bool> {
        if members > 1 && self.homogeneity.state == DeclarationState::NotApplicable {
            return Err(invalid(
                "Grupo de componentes exige homogeneidade técnica declarada ou pendente.",
            ));
        }
        let mut complete = true;
        let declarations = [
            ("homogeneity", &self.homogeneity),
            ("cause", &self.cause),
            ("inspection", &self.inspection),
            ("condition", &self.condition),
            ("hypotheses", &self.hypotheses),
            ("basis", &self.basis),
        ];
        for (field, declaration) in declarations {
            declaration.validate()?;
            if declaration.pending() {
                pending.push(format!("treatment:{treatment}:memory:{field}"));
                complete = false;
            }
        }
        for (field, datum) in [("age", &self.age), ("usefulLife", &self.useful_life)] {
            if datum.pending()? {
                pending.push(format!("treatment:{treatment}:memory:{field}"));
                complete = false;
            }
        }
        Ok(complete)
    }
}

/// Valor residual do componente ou grupo e a memória que o sustenta.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Residual {
    pub amount: Price,
    pub basis: Declaration,
}

/// Taxa de perda d ou coeficiente remanescente k (d=1−k); não são intercambiáveis por omissão.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CoefficientKind {
    LossRate,
    RemainingCoefficient,
}

/// Coeficiente documentado e a fonte que chegou a ele.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Coefficient {
    pub kind: CoefficientKind,
    pub amount: Price,
    pub source: Declaration,
}

/// Se a recomposição já está na reprodução: incluída é recusada como segunda dedução.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum InclusionState {
    Excluded,
    Included,
    Pending,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Inclusion {
    pub state: InclusionState,
    pub statement: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub evidence_ids: Vec<String>,
}

/// Escopo da reprodução que um orçamento de recomposição recompõe.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScopeMapping {
    pub recomposition_id: String,
    pub reproduction_scope_keys: Vec<String>,
    pub basis: Declaration,
}

/// Via de depreciação do tratamento.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(
    tag = "method",
    rename_all = "snake_case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum Approach {
    DocumentedCoefficient {
        residual: Residual,
        coefficient: Coefficient,
    },
    Analytical {
        recomposition_ids: Vec<String>,
        inclusion: Inclusion,
        scope_map: Vec<ScopeMapping>,
    },
}

/// Tratamento de um componente ou grupo homogêneo da reprodução.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Treatment {
    pub id: String,
    pub component_ids: Vec<String>,
    pub memory: Memory,
    pub approach: Approach,
}

/// Depreciação declarada no caso sobre a composição do custo. Terreno não é entrada.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Depreciation {
    pub treatments: Vec<Treatment>,
    /// Orçamentos de recomposição à condição de nova, precificados nas fontes da composição.
    pub recompositions: Vec<Budget>,
    pub foundation: framing::FoundationReview,
}

/// Memória da via aplicada; o que não se aplica à via não aparece, em vez de valer zero.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(
    tag = "method",
    rename_all = "snake_case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum Detail {
    DocumentedCoefficient {
        residual: Option<Amount>,
        depreciable_base: Option<Amount>,
        kind: CoefficientKind,
        provided: Option<String>,
        loss_rate: Option<String>,
    },
    Analytical {
        recompositions: Vec<ComponentReproduction>,
        recomposition_total: Option<Amount>,
    },
}

/// Reedição de um tratamento: R, perda e CB, cada um ausente quando indisponível.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TreatmentReedition {
    pub id: String,
    pub component_ids: Vec<String>,
    pub scope_keys: Vec<String>,
    pub reproduction: Option<Amount>,
    pub detail: Detail,
    pub loss: Option<Amount>,
    pub reedition: Option<Amount>,
}

/// Motivo pelo qual o CB não pode ser adotado; independente de o valor ter saído.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Refusal {
    /// Contrato e família sem qualificação executável.
    ContractNotQualified,
    /// Nenhuma fonte de custo do caso está qualificada.
    SourcesNotQualified,
    /// A reprodução tem pendência, cobertura aberta ou valor indisponível.
    ReproductionRefused,
    /// Premissa, memória ou reparo da depreciação pendente.
    PendingPremises,
    /// Algum tratamento não tem CB calculável.
    ReeditionUnavailable,
}

/// Custo de reedição conferido. Não qualifica fontes, família, grau ou caso e não habilita adoção.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Reedition {
    pub contract: Contract,
    pub arithmetic: Contract,
    pub currency: Currency,
    pub base_date: String,
    /// Sempre `improvements_only`: terreno não é depreciado nem integra o CB.
    pub scope: String,
    pub treatments: Vec<TreatmentReedition>,
    pub total: Option<Amount>,
    /// Total em duas casas menos a soma dos CB apresentados em duas casas.
    pub rounding_adjustment: Option<String>,
    pub foundation: framing::Assessment,
    pub pending_premises: Vec<String>,
    pub refusals: Vec<Refusal>,
    pub adoption_eligible: bool,
}

fn exact(amount: Option<&Amount>) -> Result<Option<Decimal>> {
    amount.map(|amount| decimal::parse(&amount.exact)).transpose()
}

fn amount(value: Option<Decimal>) -> Result<Option<Amount>> {
    value.map(Amount::of).transpose()
}

/// R do tratamento, seu escopo e se a memória está completa.
struct Base<'k> {
    reproduction: Option<Decimal>,
    scope_keys: &'k [String],
    complete: bool,
}

/// Memória e perda de uma via, a partir de R.
struct Outcome {
    detail: Detail,
    loss: Option<Decimal>,
}

/// Estado da conferência: reprodução, reparos precificados e o que cada um já consumiu.
struct Ledger<'a> {
    reproduction: BTreeMap<&'a str, &'a ComponentReproduction>,
    repairs: BTreeMap<&'a str, ComponentReproduction>,
    covered: BTreeSet<&'a str>,
    consumed: BTreeSet<&'a str>,
    pending: Vec<String>,
}

impl Depreciation {
    /// Todas as evidências citadas e o tratamento, a recomposição ou a fundamentação que as
    /// cita, para que o núcleo confira que são do próprio caso.
    pub fn citations(&self) -> impl Iterator<Item = Citation<'_>> {
        let treatments = self.treatments.iter().flat_map(|treatment| {
            let approach: Box<dyn Iterator<Item = &String>> = match &treatment.approach {
                Approach::DocumentedCoefficient { residual, coefficient } => Box::new(
                    residual.basis.evidence_ids.iter().chain(&coefficient.source.evidence_ids),
                ),
                Approach::Analytical { inclusion, scope_map, .. } => Box::new(
                    inclusion
                        .evidence_ids
                        .iter()
                        .chain(scope_map.iter().flat_map(|mapping| &mapping.basis.evidence_ids)),
                ),
            };
            cited_by(
                format!("treatment:{}", treatment.id),
                treatment.memory.evidence_ids().chain(approach),
            )
        });
        let repairs = self.recompositions.iter().flat_map(|budget| {
            cited_by(format!("recomposition:{}", budget.id), budget.evidence_ids())
        });
        treatments.chain(repairs).chain(cited_by("foundation", self.foundation.evidence_ids()))
    }

    /// Deduz a depreciação da reprodução da composição; recusa em vez de imputar zero ou truncar.
    pub fn reedit(&self, composition: &Composition) -> Result<Reedition> {
        let reproduction = composition.reproduce()?;
        if self.treatments.is_empty() || self.treatments.len() > MAX_COMPONENTS {
            return Err(invalid("A depreciação exige de 1 a 500 tratamentos identificados."));
        }
        if self.recompositions.len() > MAX_RECOMPOSITIONS {
            return Err(invalid("Declare no máximo 100 orçamentos de recomposição."));
        }
        let mut ledger = Ledger {
            reproduction: reproduction
                .components
                .iter()
                .map(|component| (component.id.as_str(), component))
                .collect(),
            repairs: BTreeMap::new(),
            covered: BTreeSet::new(),
            consumed: BTreeSet::new(),
            pending: Vec::new(),
        };
        self.price_repairs(composition, &mut ledger)?;
        let mut ids = BTreeSet::new();
        let mut treatments = Vec::with_capacity(self.treatments.len());
        for treatment in &self.treatments {
            text(&treatment.id, "Tratamento exige identificador.")?;
            if !ids.insert(&treatment.id) {
                return Err(invalid("Tratamento repetido."));
            }
            treatments.push(treatment.reedit(&mut ledger)?);
        }
        if ledger.covered.len() != ledger.reproduction.len() {
            return Err(invalid("Todo componente da reprodução exige tratamento; seria omissão."));
        }
        if ledger.consumed.len() != ledger.repairs.len() {
            return Err(invalid("Orçamento de recomposição sem tratamento que o deduza."));
        }
        let values = treatments
            .iter()
            .map(|row| exact(row.reedition.as_ref()))
            .collect::<Result<Vec<_>>>()?;
        let sum = total(values)?;
        let rounding = match sum {
            Some(sum) => {
                let shown = total(
                    treatments
                        .iter()
                        .map(|row| {
                            row.reedition.as_ref().map(|value| decimal::parse(&value.display2))
                        })
                        .map(Option::transpose)
                        .collect::<Result<Vec<_>>>()?,
                )?
                .ok_or_else(|| invalid("CB apresentado sem duas casas."))?;
                Some(decimal::money2(decimal::sub(
                    decimal::parse(&decimal::money2(sum)?)?,
                    shown,
                )?)?)
            }
            None => None,
        };
        let scope: Vec<String> =
            reproduction.components.iter().map(|component| component.id.clone()).collect();
        let foundation = framing::assess(&self.foundation, &scope, sum.is_some())?;
        let mut refusals = vec![Refusal::ContractNotQualified, Refusal::SourcesNotQualified];
        if reproduction.refusals.iter().any(|refusal| {
            !matches!(
                refusal,
                ReproductionRefusal::ContractNotQualified
                    | ReproductionRefusal::SourcesNotQualified
                    | ReproductionRefusal::ReproductionIsNotReedition
            )
        }) {
            refusals.push(Refusal::ReproductionRefused);
        }
        if !ledger.pending.is_empty() {
            refusals.push(Refusal::PendingPremises);
        }
        if sum.is_none() {
            refusals.push(Refusal::ReeditionUnavailable);
        }
        let mut pending_premises = reproduction.pending_premises.clone();
        for premise in ledger.pending {
            if !pending_premises.contains(&premise) {
                pending_premises.push(premise);
            }
        }
        Ok(Reedition {
            contract: contract(),
            arithmetic: decimal::contract(),
            currency: reproduction.currency,
            base_date: reproduction.base_date.clone(),
            scope: "improvements_only".into(),
            treatments,
            total: amount(sum)?,
            rounding_adjustment: rounding,
            foundation,
            pending_premises,
            refusals,
            adoption_eligible: false,
        })
    }

    /// Precifica os orçamentos de recomposição nas fontes da composição, pelo mesmo caminho do
    /// orçamento da reprodução (linhas, incidência e cobertura).
    fn price_repairs<'a>(
        &'a self,
        composition: &Composition,
        ledger: &mut Ledger<'a>,
    ) -> Result<()> {
        let mut context = composition.context()?;
        let baseline = context.pending.len();
        let mut scopes = BTreeSet::new();
        for budget in &self.recompositions {
            text(&budget.id, "Recomposição exige identificador.")?;
            if ledger.reproduction.contains_key(budget.id.as_str())
                || ledger.repairs.contains_key(budget.id.as_str())
            {
                return Err(invalid(
                    "Recomposição repete identificador de outra recomposição ou componente.",
                ));
            }
            if budget.scope_keys.is_empty() {
                return Err(invalid("Recomposição exige escopo identificado."));
            }
            for key in &budget.scope_keys {
                text(key, "Chave de escopo vazia.")?;
                if !scopes.insert(key) {
                    return Err(invalid(
                        "O mesmo serviço em duas recomposições seria contado duas vezes.",
                    ));
                }
            }
            let priced = budget.reproduce(ItemRole::Recomposition, &mut context)?;
            if std::mem::take(&mut context.coverage_pending) {
                let item = PricedItem { role: ItemRole::Recomposition, id: &budget.id };
                ledger.pending.push(item.premise("coverage"));
            }
            ledger.repairs.insert(&budget.id, priced);
        }
        ledger.pending.extend(context.pending.drain(baseline..));
        Ok(())
    }
}

impl Treatment {
    fn reedit<'a>(&'a self, ledger: &mut Ledger<'a>) -> Result<TreatmentReedition> {
        if self.component_ids.is_empty() {
            return Err(invalid("Tratamento exige os componentes que deprecia."));
        }
        let mut values = Vec::with_capacity(self.component_ids.len());
        let mut scope_keys = Vec::new();
        for id in &self.component_ids {
            let component = ledger.reproduction.get(id.as_str()).ok_or_else(|| {
                invalid("Tratamento aponta componente que não está na reprodução.")
            })?;
            if !ledger.covered.insert(id.as_str()) {
                return Err(invalid("Uma reprodução não recebe duas depreciações."));
            }
            values.push(exact(component.reproduction.as_ref())?);
            scope_keys.extend(component.scope_keys.iter().cloned());
        }
        let reproduction = total(values)?;
        let base = Base {
            reproduction,
            scope_keys: &scope_keys,
            complete: self.memory.complete(
                &self.id,
                self.component_ids.len(),
                &mut ledger.pending,
            )?,
        };
        let outcome = match &self.approach {
            Approach::DocumentedCoefficient { residual, coefficient } => {
                self.coefficient(residual, coefficient, &base, ledger)?
            }
            Approach::Analytical { recomposition_ids, inclusion, scope_map } => {
                self.analytical(recomposition_ids, inclusion, scope_map, &base, ledger)?
            }
        };
        let reedition =
            reproduction.zip(outcome.loss).map(|(r, loss)| decimal::sub(r, loss)).transpose()?;
        Ok(TreatmentReedition {
            id: self.id.clone(),
            component_ids: self.component_ids.clone(),
            scope_keys,
            reproduction: amount(reproduction)?,
            detail: outcome.detail,
            loss: amount(outcome.loss)?,
            reedition: amount(reedition)?,
        })
    }

    fn premise(&self, ledger: &mut Ledger<'_>, pending: bool, field: &str) -> bool {
        if pending {
            ledger.pending.push(format!("treatment:{}:{field}", self.id));
        }
        pending
    }

    fn coefficient(
        &self,
        residual: &Residual,
        coefficient: &Coefficient,
        base: &Base<'_>,
        ledger: &mut Ledger<'_>,
    ) -> Result<Outcome> {
        let reproduction = base.reproduction;
        residual.basis.validate()?;
        coefficient.source.validate()?;
        if residual.basis.state == DeclarationState::NotApplicable
            || coefficient.source.state == DeclarationState::NotApplicable
        {
            return Err(invalid(
                "Residual e coeficiente exigem memória e fonte declaradas ou pendentes.",
            ));
        }
        let vr = residual.amount.amount("O valor residual")?;
        let provided = coefficient.amount.amount("O coeficiente")?;
        let mut complete = base.complete;
        complete &= !self.premise(ledger, vr.is_none(), "residual");
        complete &= !self.premise(ledger, residual.basis.pending(), "residualBasis");
        complete &= !self.premise(ledger, provided.is_none(), "coefficient");
        complete &= !self.premise(ledger, coefficient.source.pending(), "coefficientSource");
        if provided.is_some_and(|value| value > Decimal::ONE) {
            return Err(invalid("Taxa de perda e coeficiente remanescente ficam em [0;1]."));
        }
        if vr.zip(reproduction).is_some_and(|(vr, r)| vr > r) {
            return Err(invalid("O valor residual fica entre 0 e a reprodução (0≤VR≤R)."));
        }
        let rate = provided
            .map(|value| match coefficient.kind {
                CoefficientKind::LossRate => Ok(value),
                CoefficientKind::RemainingCoefficient => decimal::sub(Decimal::ONE, value),
            })
            .transpose()?;
        let depreciable = reproduction.zip(vr).map(|(r, vr)| decimal::sub(r, vr)).transpose()?;
        let loss = depreciable
            .zip(rate)
            .filter(|_| complete)
            .map(|(base, rate)| decimal::mul(base, rate))
            .transpose()?;
        Ok(Outcome {
            detail: Detail::DocumentedCoefficient {
                residual: amount(vr)?,
                depreciable_base: amount(depreciable)?,
                kind: coefficient.kind,
                provided: provided.map(|value| value.to_string()),
                loss_rate: rate.map(|value| value.to_string()),
            },
            loss,
        })
    }

    fn analytical(
        &self,
        ids: &[String],
        inclusion: &Inclusion,
        scope_map: &[ScopeMapping],
        base: &Base<'_>,
        ledger: &mut Ledger<'_>,
    ) -> Result<Outcome> {
        let reproduction = base.reproduction;
        if ids.is_empty() {
            return Err(invalid("A via analítica exige orçamento de recomposição identificado."));
        }
        text(&inclusion.statement, "A conciliação com a reprodução exige declaração.")?;
        unique_evidence(&inclusion.evidence_ids)?;
        if inclusion.state == InclusionState::Included {
            return Err(invalid(
                "Recomposição já incluída na reprodução não recebe nova dedução de perda.",
            ));
        }
        let mut complete = base.complete;
        complete &= !self.premise(ledger, inclusion.state == InclusionState::Pending, "inclusion");
        let mut recompositions = Vec::with_capacity(ids.len());
        for id in ids {
            let (key, repair) = ledger.repairs.get_key_value(id.as_str()).ok_or_else(|| {
                invalid("A via analítica cita recomposição que não está no caso.")
            })?;
            let (key, repair) = (*key, repair.clone());
            if !ledger.consumed.insert(key) {
                return Err(invalid(
                    "O mesmo orçamento de recomposição não é deduzido duas vezes.",
                ));
            }
            recompositions.push(repair);
        }
        let scope: BTreeSet<_> = base.scope_keys.iter().collect();
        let mut mapped_ids = BTreeSet::new();
        let mut mapped_keys = BTreeSet::new();
        for mapping in scope_map {
            mapping.basis.validate()?;
            let keys: BTreeSet<_> = mapping.reproduction_scope_keys.iter().collect();
            if mapping.basis.state == DeclarationState::NotApplicable
                || !ids.contains(&mapping.recomposition_id)
                || !mapped_ids.insert(&mapping.recomposition_id)
                || keys.is_empty()
                || keys.len() != mapping.reproduction_scope_keys.len()
                || !keys.is_subset(&scope)
            {
                return Err(invalid(
                    "Cada recomposição exige um mapa próprio, sem repetição, para o escopo do \
                     tratamento.",
                ));
            }
            complete &= !self.premise(
                ledger,
                mapping.basis.pending(),
                &format!("scopeMap:{}", mapping.recomposition_id),
            );
            mapped_keys.extend(keys);
        }
        if mapped_ids.len() != ids.len() || mapped_keys != scope {
            return Err(invalid(
                "O mapa analítico cobre todas as recomposições e todo o escopo do tratamento.",
            ));
        }
        let repair_total = total(
            recompositions
                .iter()
                .map(|repair| exact(repair.reproduction.as_ref()))
                .collect::<Result<Vec<_>>>()?,
        )?;
        if repair_total.zip(reproduction).is_some_and(|(loss, r)| loss > r) {
            return Err(invalid(
                "Recomposição acima da reprodução coberta: reexamine a abordagem; a perda não é \
                 truncada.",
            ));
        }
        Ok(Outcome {
            detail: Detail::Analytical {
                recompositions,
                recomposition_total: amount(repair_total)?,
            },
            loss: repair_total.filter(|_| complete),
        })
    }
}
