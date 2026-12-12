//! Cenários, sensibilidades e escolha justificada da renda e do involutivo (R5,
//! `urban-income-scenarios@1.0.0`).
//!
//! O cenário base é a própria declaração da família no caso (R2, R3 ou R4); adverso e favorável
//! declaram premissas completas da mesma família, na mesma base monetária, com nome e
//! justificativa. Cada sensibilidade altera só os caminhos de uma dimensão sobre o base (as
//! fontes podem mudar junto), e o motor confere essa individualidade em vez de confiar no rótulo.
//! Todos os resultados vêm do contrato de cada família, sem recalcular nada de outro modo; as
//! diferenças contra o base são exatas sobre os valores publicados, com o erro das duas pontas.
//!
//! Nenhum cenário tem probabilidade, cobertura ou intervalo de confiança, e nenhuma média é
//! calculada. A escolha aponta um dos três cenários calculados, com justificativa e responsável;
//! sensibilidade é evidência da decisão e nunca é adotável. A escolha é avaliada e recusada quando
//! o contrato não é qualificado, quando o objeto é empreendimento autônomo (NBR 14653-4) ou quando
//! o cenário escolhido tem recusas próprias, inclusive valor zero ou negativo, que fica visível.
//!
//! Diferenças em relação à origem (`aimob-privado@85cf6cf5`, `income/analysis.rs`): lá a análise
//! comparava fatos congelados de execuções do servidor e só admitia sensibilidade de taxa; aqui
//! os cenários são premissas do documento selado, calculados juntos, e a sensibilidade cobre as
//! dimensões pertinentes de cada família. A natureza econômica (`economicNature`) da R2 antiga
//! entra nas recusas de adoção.
use super::capitalization::Capitalization;
use super::dcf::Dcf;
use super::involutive::Involutive;
use super::schedule::Schedule;
use super::{Result, SourceEvidence, invalid, text};
use crate::EngineError;
use crate::canonical::canonical_hash;
use crate::financial::decimal::{self, Contract};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeSet;

/// Máximo de sensibilidades declaradas.
pub const MAX_SENSITIVITIES: usize = 100;

fn protocol() -> Value {
    serde_json::from_str(include_str!("../../../../../protocols/urban-income-scenarios/1.0.0.json"))
        .expect("bundled income scenarios protocol")
}

/// Versão e hash canônico do contrato de cenários.
pub fn contract() -> Contract {
    Contract {
        version: "1.0.0".into(),
        sha256: canonical_hash(&protocol()).expect("finite income scenarios protocol"),
    }
}

/// Família de renda comparada.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Family {
    Capitalization,
    Dcf,
    Involutive,
}

/// Premissas completas de uma família, como o contrato da própria família as declara.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(tag = "family", rename_all = "snake_case", deny_unknown_fields)]
pub enum Premises {
    Capitalization { capitalization: Box<Capitalization> },
    Dcf { schedule: Box<Schedule>, dcf: Box<Dcf> },
    Involutive { involutive: Box<Involutive> },
}

impl Premises {
    pub fn family(&self) -> Family {
        match self {
            Self::Capitalization { .. } => Family::Capitalization,
            Self::Dcf { .. } => Family::Dcf,
            Self::Involutive { .. } => Family::Involutive,
        }
    }

    /// Fontes citadas pelas premissas, para que o núcleo confira as evidências do caso.
    pub fn sources(&self) -> Vec<&SourceEvidence> {
        match self {
            Self::Capitalization { capitalization } => capitalization.sources().collect(),
            Self::Dcf { schedule, dcf } => {
                let mut sources = vec![&schedule.flows_source];
                if let Some(rate) = &schedule.discount_rate {
                    sources.push(&rate.source);
                    sources.extend(&rate.nonpositive_justification);
                }
                sources.extend(dcf.sources());
                sources
            }
            Self::Involutive { involutive } => involutive.sources(),
        }
    }

    /// Base monetária comum a todas as premissas da família.
    pub fn monetary_basis(&self) -> &super::MonetaryBasis {
        match self {
            Self::Capitalization { capitalization } => &capitalization.monetary_basis,
            Self::Dcf { schedule, .. } => &schedule.monetary_basis,
            Self::Involutive { involutive } => &involutive.monetary_basis,
        }
    }

    /// Confere as premissas pelo contrato da família sem descontar nenhum fluxo. A capitalização
    /// não desconta: conferi-la é calculá-la, como a gravação dela já faz.
    fn check(&self) -> Result<()> {
        match self {
            Self::Capitalization { capitalization } => capitalization.capitalize().map(|_| ()),
            Self::Dcf { schedule, dcf } => dcf.check(schedule),
            Self::Involutive { involutive } => involutive.check(),
        }
    }

    /// Resultado do contrato da família, sem nenhum cálculo próprio.
    fn compute(&self) -> Result<Computed> {
        let memory = match self {
            Self::Capitalization { capitalization } => {
                serde_json::to_value(capitalization.capitalize()?)
            }
            Self::Dcf { schedule, dcf } => serde_json::to_value(dcf.value(schedule)?),
            Self::Involutive { involutive } => serde_json::to_value(involutive.value()?),
        }
        .map_err(|_| invalid("Resultado da família não serializável."))?;
        Computed::of(memory)
    }
}

/// Classificação econômica real do objeto, que prevalece sobre o rótulo do cadastro.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum NatureKind {
    UrbanProperty,
    HypotheticalUrbanLand,
    AutonomousEnterprise,
}

/// Natureza econômica declarada, com fonte.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EconomicNature {
    pub kind: NatureKind,
    pub source: SourceEvidence,
}

/// Papel de um cenário principal.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Base,
    Adverse,
    Favorable,
}

/// Nome e justificativa do cenário base; as premissas são as da família no caso.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BaseScenario {
    pub name: String,
    pub justification: String,
}

/// Cenário adverso ou favorável: premissas completas da mesma família.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AlternativeScenario {
    pub name: String,
    pub justification: String,
    pub premises: Premises,
}

/// Dimensão de uma sensibilidade; a pertinência depende da família.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Dimension {
    Rate,
    RentOrPrice,
    Vacancy,
    Default,
    Cost,
    Recovery,
    CashFlows,
    Absorption,
    Timing,
    Residual,
    Acquisition,
}

/// Variação individual declarada sobre o base: premissas completas que só diferem na dimensão.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Sensitivity {
    pub id: String,
    pub dimension: Dimension,
    pub justification: String,
    pub premises: Premises,
}

/// Escolha profissional de um cenário calculado, com justificativa e responsável.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Choice {
    pub scenario: Role,
    pub justification: String,
    pub professional_name: String,
    pub professional_registration: String,
}

/// Declaração dos cenários do caso. O base vem da família declarada no próprio caso.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Scenarios {
    pub family: Family,
    pub economic_nature: EconomicNature,
    pub base: BaseScenario,
    pub adverse: AlternativeScenario,
    pub favorable: AlternativeScenario,
    #[serde(default)]
    pub sensitivities: Vec<Sensitivity>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub choice: Option<Choice>,
}

/// Sinal do valor publicado.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Sign {
    Positive,
    Zero,
    Negative,
}

fn sign_of(value: Decimal) -> Sign {
    if value.is_zero() {
        Sign::Zero
    } else if value.is_sign_negative() {
        Sign::Negative
    } else {
        Sign::Positive
    }
}

/// Valor publicado pela família, como ela o publicou.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Published {
    pub amount: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display2: Option<String>,
    pub sign: Sign,
    pub representation: String,
    pub absolute_error_bound: String,
}

/// Resultado da família: valor, recusas e pendências próprias e a memória completa.
struct Computed {
    value: Published,
    refusals: Vec<String>,
    pending_premises: Vec<String>,
    memory: Value,
}

impl Computed {
    fn of(memory: Value) -> Result<Self> {
        let value = &memory["value"];
        let field = |key: &str| {
            value[key]
                .as_str()
                .map(str::to_owned)
                .ok_or_else(|| invalid("Valor da família sem campo publicado."))
        };
        let strings = |key: &str| -> Vec<String> {
            memory[key]
                .as_array()
                .map(|items| items.iter().filter_map(|v| v.as_str().map(str::to_owned)).collect())
                .unwrap_or_default()
        };
        let published = Published {
            amount: field("amount")?,
            display2: value["display2"].as_str().map(str::to_owned),
            sign: serde_json::from_value(value["sign"].clone())
                .map_err(|_| invalid("Sinal da família desconhecido."))?,
            representation: field("representation")?,
            absolute_error_bound: field("absoluteErrorBound")?,
        };
        Ok(Self {
            value: published,
            refusals: strings("refusals"),
            pending_premises: strings("pendingPremises"),
            memory,
        })
    }
}

/// Diferença exata entre valores publicados, com o erro somado das duas pontas.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Difference {
    pub amount: String,
    /// Duas casas só quando as duas pontas do erro concordam no centavo.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display2: Option<String>,
    /// Sinal sustentado pelas duas pontas do erro; `None` quando o erro cobre o zero.
    pub sign: Option<Sign>,
    pub absolute_error_bound: String,
}

fn difference(base: &Published, other: &Published) -> Result<Difference> {
    let amount = decimal::sub(decimal::parse(&other.amount)?, decimal::parse(&base.amount)?)?;
    let bound = decimal::add(
        decimal::parse(&other.absolute_error_bound)?,
        decimal::parse(&base.absolute_error_bound)?,
    )?;
    let low = decimal::money2(decimal::sub(amount, bound)?)?;
    let high = decimal::money2(decimal::add(amount, bound)?)?;
    let sustained = bound.is_zero() || amount.abs() > bound;
    Ok(Difference {
        amount: amount.normalize().to_string(),
        display2: (low == high).then_some(low),
        sign: sustained.then(|| sign_of(amount)),
        absolute_error_bound: bound.normalize().to_string(),
    })
}

/// Cenário calculado: premissas alteradas contra o base, valor, recusas e memória da família.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScenarioResult {
    pub role: Role,
    pub name: String,
    pub justification: String,
    /// Caminhos das premissas que diferem do base (vazio no próprio base).
    pub changed_premises: Vec<String>,
    pub value: Published,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub difference_from_base: Option<Difference>,
    pub refusals: Vec<String>,
    pub pending_premises: Vec<String>,
    /// Memória completa da família, como o contrato dela a publica.
    pub memory: Value,
}

/// Sensibilidade calculada: a dimensão conferida, as premissas alteradas e a variação.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SensitivityResult {
    pub id: String,
    pub dimension: Dimension,
    pub justification: String,
    pub changed_premises: Vec<String>,
    pub value: Published,
    pub difference_from_base: Difference,
    pub refusals: Vec<String>,
    pub memory: Value,
}

/// Motivo pelo qual a escolha não pode ser adotada.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum AdoptionRefusal {
    /// Contrato de cenários e famílias sem qualificação executável.
    ContractNotQualified,
    /// Nenhum cenário foi escolhido.
    NoChoice,
    /// Nenhuma sensibilidade acompanha a decisão.
    NoSensitivity,
    /// Empreendimento autônomo: exige a NBR 14653-4, fora deste contrato.
    Part4Required,
    /// O cenário escolhido tem recusas próprias (inclusive valor zero ou negativo).
    ChosenScenarioRefused,
}

/// Escolha avaliada: o cenário apontado, seu valor e as recusas. Nunca média, nunca valor livre.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Adoption {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub choice: Option<Choice>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chosen_value: Option<Published>,
    /// Recusas do cenário escolhido, como a família as publicou.
    pub chosen_scenario_refusals: Vec<String>,
    pub refusals: Vec<AdoptionRefusal>,
    pub adoption_eligible: bool,
}

/// Análise de cenários conferida. Não qualifica nada e não habilita adoção.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Analysis {
    pub contract: Contract,
    pub family: Family,
    pub family_contract: Contract,
    pub economic_nature: EconomicNature,
    /// Hash canônico das premissas do base e da declaração dos cenários.
    pub input_hash: String,
    pub scenarios: Vec<ScenarioResult>,
    pub sensitivities: Vec<SensitivityResult>,
    pub supported_dimensions: Vec<Dimension>,
    pub examined_dimensions: Vec<Dimension>,
    pub pending_dimensions: Vec<Dimension>,
    pub adoption: Adoption,
}

/// Dimensões pertinentes da família e os caminhos de premissa de cada uma.
fn dimensions(family: Family) -> &'static [(Dimension, &'static [&'static str])] {
    match family {
        Family::Capitalization => &[
            (Dimension::Rate, &["/capitalization/capitalizationRate/value"]),
            (Dimension::RentOrPrice, &["/capitalization/income/grossMonthlyRent"]),
            (Dimension::Vacancy, &["/capitalization/income/vacancyRate"]),
            (Dimension::Default, &["/capitalization/income/defaultRate"]),
            (Dimension::Cost, &["/capitalization/income/expenses/*/amount"]),
            (Dimension::Recovery, &["/capitalization/income/recoveries/*/amount"]),
        ],
        Family::Dcf => &[
            (Dimension::Rate, &["/schedule/discountRate/value"]),
            (Dimension::CashFlows, &["/schedule/initialFlow", "/schedule/monthlyFlows/*"]),
            (
                Dimension::Residual,
                &[
                    "/dcf/residual/grossSalePrice",
                    "/dcf/residual/exitExpenses/*/amount",
                    "/dcf/residual/monthlyNetIncome/*",
                    "/dcf/residual/exitCapitalizationRate/value",
                ],
            ),
        ],
        Family::Involutive => &[
            (Dimension::Rate, &["/involutive/discountRate/value"]),
            (Dimension::RentOrPrice, &["/involutive/project/products/*/unitPrice"]),
            (
                Dimension::Cost,
                &["/involutive/project/budgets/*/amount", "/involutive/payments/*/amount"],
            ),
            (Dimension::Absorption, &["/involutive/sales/*/quantity"]),
            (
                Dimension::Timing,
                &[
                    "/involutive/horizonMonths",
                    "/involutive/sales/*/month",
                    "/involutive/payments/*/month",
                    "/involutive/acquisitionCharges/*/month",
                ],
            ),
            (
                Dimension::Residual,
                &[
                    "/involutive/residual/exitExpenses/*/amount",
                    "/involutive/residual/monthlyNetIncome/*",
                    "/involutive/residual/exitCapitalizationRate/value",
                ],
            ),
            (Dimension::Acquisition, &["/involutive/acquisitionCharges/*/coefficient"]),
        ],
    }
}

/// Chaves cujo conteúdo é fonte ou justificativa: mudam junto com a premissa sem ser premissa.
const EVIDENCE_KEYS: [&str; 10] = [
    "source",
    "rentSource",
    "vacancySource",
    "defaultSource",
    "flowsSource",
    "saleSource",
    "incomeSource",
    "stabilization",
    "justification",
    "nonpositiveJustification",
];

/// Caminhos (índices como `*`) em que `after` difere de `before`, fora das fontes.
fn changed_paths(before: &Value, after: &Value, path: &str, out: &mut BTreeSet<String>) {
    match (before, after) {
        (Value::Object(left), Value::Object(right)) => {
            let keys: BTreeSet<&String> = left.keys().chain(right.keys()).collect();
            for key in keys {
                if EVIDENCE_KEYS.contains(&key.as_str()) {
                    continue;
                }
                let next = format!("{path}/{key}");
                match (left.get(key), right.get(key)) {
                    (Some(l), Some(r)) => changed_paths(l, r, &next, out),
                    (l, r) if l != r => {
                        out.insert(next);
                    }
                    _ => {}
                }
            }
        }
        (Value::Array(left), Value::Array(right)) if left.len() == right.len() => {
            for (l, r) in left.iter().zip(right) {
                changed_paths(l, r, &format!("{path}/*"), out);
            }
        }
        (l, r) if l != r => {
            out.insert(path.to_owned());
        }
        _ => {}
    }
}

fn premises_value(premises: &Premises) -> Result<Value> {
    serde_json::to_value(premises).map_err(|_| invalid("Premissas não serializáveis."))
}

fn changes(base: &Value, premises: &Premises) -> Result<BTreeSet<String>> {
    let mut out = BTreeSet::new();
    changed_paths(base, &premises_value(premises)?, "", &mut out);
    Ok(out)
}

/// Dimensão de cada caminho alterado; recusa caminho que não é premissa de dimensão alguma.
fn classify(family: Family, paths: &BTreeSet<String>) -> Result<BTreeSet<Dimension>> {
    let table = dimensions(family);
    paths
        .iter()
        .map(|path| {
            table
                .iter()
                .find(|(_, patterns)| patterns.contains(&path.as_str()))
                .map(|(dimension, _)| *dimension)
                .ok_or_else(|| {
                    invalid(&format!(
                        "Altera {path}, que não é premissa individual de dimensão alguma da família."
                    ))
                })
        })
        .collect()
}

fn family_contract(family: Family) -> Contract {
    match family {
        Family::Capitalization => super::capitalization::contract(),
        Family::Dcf => super::dcf::contract(),
        Family::Involutive => super::involutive::contract(),
    }
}

/// Recusa da família precedida do cenário ou da sensibilidade em que ela ocorreu.
fn within(subject: &str, error: EngineError) -> EngineError {
    match error {
        EngineError::Domain(message) => invalid(&format!("{subject}: {message}")),
        other => other,
    }
}

/// Cenário como a recusa o nomeia: o papel e o nome declarado, quando houver.
fn scenario_label(role: Role, name: &str) -> String {
    let role = match role {
        Role::Base => "base",
        Role::Adverse => "adverso",
        Role::Favorable => "favorável",
    };
    match name.trim() {
        "" => format!("Cenário {role}"),
        name => format!("Cenário {role} “{name}”"),
    }
}

impl Choice {
    /// A escolha exige justificativa e responsável identificado.
    fn check(&self) -> Result<()> {
        text(&self.justification, "Justifique a escolha do cenário.")?;
        text(&self.professional_name, "Identifique o responsável pela escolha.")?;
        text(
            &self.professional_registration,
            "Informe o registro profissional do responsável pela escolha.",
        )
    }
}

/// Declaração conferida sobre o base, antes de qualquer cálculo: os caminhos que cada cenário e
/// cada sensibilidade alteram.
struct CheckedDeclaration {
    base_value: Value,
    adverse_changes: BTreeSet<String>,
    favorable_changes: BTreeSet<String>,
    /// Na ordem das sensibilidades declaradas.
    sensitivity_changes: Vec<BTreeSet<String>>,
}

impl Sensitivity {
    /// A sensibilidade como a recusa a nomeia.
    fn label(&self) -> String {
        format!("Sensibilidade “{}”", self.id)
    }
}

impl Scenarios {
    /// Premissas das alternativas e das sensibilidades, com o nome que a recusa cita.
    pub fn labeled_premises(&self) -> impl Iterator<Item = (String, &Premises)> {
        [(Role::Adverse, &self.adverse), (Role::Favorable, &self.favorable)]
            .into_iter()
            .map(|(role, scenario)| (scenario_label(role, &scenario.name), &scenario.premises))
            .chain(self.sensitivities.iter().map(|s| (s.label(), &s.premises)))
    }

    fn base_label(&self) -> String {
        scenario_label(Role::Base, &self.base.name)
    }

    /// Confere nome, justificativa e premissas alteradas de uma alternativa.
    fn alternative_changes(
        role: Role,
        scenario: &AlternativeScenario,
        base_value: &Value,
    ) -> Result<BTreeSet<String>> {
        let label = scenario_label(role, &scenario.name);
        text(&scenario.name, &format!("{label}: dê nome ao cenário."))?;
        text(&scenario.justification, &format!("{label}: justifique o cenário."))?;
        let changed = changes(base_value, &scenario.premises)?;
        if changed.is_empty() {
            return Err(invalid(&format!(
                "{label}: não altera premissa alguma do base; declare as premissas que mudam."
            )));
        }
        Ok(changed)
    }

    /// Confere identificador, justificativa e dimensão de cada sensibilidade.
    fn sensitivity_changes(&self, base_value: &Value) -> Result<Vec<BTreeSet<String>>> {
        if self.sensitivities.len() > MAX_SENSITIVITIES {
            return Err(invalid("Declare no máximo 100 sensibilidades."));
        }
        let mut ids = BTreeSet::new();
        let mut changes_by_sensitivity = Vec::with_capacity(self.sensitivities.len());
        for sensitivity in &self.sensitivities {
            text(&sensitivity.id, "Identifique a sensibilidade.")?;
            let label = sensitivity.label();
            if !ids.insert(sensitivity.id.as_str()) {
                return Err(invalid(&format!(
                    "{label}: sensibilidades exigem identificador único."
                )));
            }
            text(&sensitivity.justification, &format!("{label}: justifique a faixa."))?;
            if !dimensions(self.family).iter().any(|(d, _)| *d == sensitivity.dimension) {
                return Err(invalid(&format!("{label}: a dimensão não pertence à família.")));
            }
            let changed = changes(base_value, &sensitivity.premises)?;
            let found = classify(self.family, &changed).map_err(|error| within(&label, error))?;
            if found.len() != 1 || !found.contains(&sensitivity.dimension) {
                return Err(invalid(&format!(
                    "{label}: deve alterar só premissas da dimensão declarada, mantendo as demais."
                )));
            }
            changes_by_sensitivity.push(changed);
        }
        Ok(changes_by_sensitivity)
    }

    fn alternative(
        role: Role,
        scenario: &AlternativeScenario,
        changed: BTreeSet<String>,
        base: &Computed,
    ) -> Result<ScenarioResult> {
        let label = scenario_label(role, &scenario.name);
        let computed = scenario.premises.compute().map_err(|error| within(&label, error))?;
        Ok(ScenarioResult {
            role,
            name: scenario.name.clone(),
            justification: scenario.justification.clone(),
            changed_premises: changed.into_iter().collect(),
            difference_from_base: Some(
                difference(&base.value, &computed.value).map_err(|error| within(&label, error))?,
            ),
            value: computed.value,
            refusals: computed.refusals,
            pending_premises: computed.pending_premises,
            memory: computed.memory,
        })
    }

    /// Confere a declaração e as premissas de cada cenário e sensibilidade sem descontar nenhum
    /// fluxo. As recusas que dependem de um valor calculado só aparecem em [`Scenarios::analyze`].
    pub fn check(&self, base: &Premises) -> Result<()> {
        self.checked_declaration(base)?;
        base.check().map_err(|error| within(&self.base_label(), error))?;
        for (label, premises) in self.labeled_premises() {
            premises.check().map_err(|error| within(&label, error))?;
        }
        Ok(())
    }

    /// Confere tudo o que não depende do contrato da família: a declaração contra o base.
    fn checked_declaration(&self, base: &Premises) -> Result<CheckedDeclaration> {
        if base.family() != self.family {
            return Err(invalid("O cenário base deve ser a família declarada nos cenários."));
        }
        self.economic_nature.source.validate()?;
        text(&self.base.name, "Dê nome ao cenário base.")?;
        text(&self.base.justification, "Justifique o cenário base.")?;
        let names = [&self.base.name, &self.adverse.name, &self.favorable.name];
        if names.iter().map(|n| n.trim()).collect::<BTreeSet<_>>().len() != 3 {
            return Err(invalid("Base, adverso e favorável exigem nomes distintos."));
        }
        let basis = base.monetary_basis();
        for (label, premises) in self.labeled_premises() {
            if premises.family() != self.family {
                return Err(invalid(&format!(
                    "{label}: cenários e sensibilidades exigem a família do base."
                )));
            }
            if premises.monetary_basis() != basis {
                return Err(invalid(&format!(
                    "{label}: cenários e sensibilidades compartilham a moeda, a data-base e o regime do base; readote as premissas do base."
                )));
            }
        }
        let base_value = premises_value(base)?;
        let checked = CheckedDeclaration {
            adverse_changes: Self::alternative_changes(Role::Adverse, &self.adverse, &base_value)?,
            favorable_changes: Self::alternative_changes(
                Role::Favorable,
                &self.favorable,
                &base_value,
            )?,
            sensitivity_changes: self.sensitivity_changes(&base_value)?,
            base_value,
        };
        self.choice.as_ref().map(Choice::check).transpose()?;
        Ok(checked)
    }

    /// Confere a declaração sobre as premissas do base e calcula cenários e sensibilidades.
    pub fn analyze(&self, base: &Premises) -> Result<Analysis> {
        let CheckedDeclaration {
            base_value,
            adverse_changes,
            favorable_changes,
            sensitivity_changes,
        } = self.checked_declaration(base)?;
        let computed = base.compute().map_err(|error| within(&self.base_label(), error))?;
        let base_result = ScenarioResult {
            role: Role::Base,
            name: self.base.name.clone(),
            justification: self.base.justification.clone(),
            changed_premises: Vec::new(),
            value: computed.value.clone(),
            difference_from_base: None,
            refusals: computed.refusals.clone(),
            pending_premises: computed.pending_premises.clone(),
            memory: computed.memory.clone(),
        };
        let adverse = Self::alternative(Role::Adverse, &self.adverse, adverse_changes, &computed)?;
        let favorable =
            Self::alternative(Role::Favorable, &self.favorable, favorable_changes, &computed)?;

        let supported: Vec<Dimension> = dimensions(self.family).iter().map(|(d, _)| *d).collect();
        let mut sensitivities = Vec::with_capacity(self.sensitivities.len());
        for (sensitivity, changed) in self.sensitivities.iter().zip(sensitivity_changes) {
            let label = sensitivity.label();
            let result = sensitivity.premises.compute().map_err(|error| within(&label, error))?;
            sensitivities.push(SensitivityResult {
                id: sensitivity.id.clone(),
                dimension: sensitivity.dimension,
                justification: sensitivity.justification.clone(),
                changed_premises: changed.into_iter().collect(),
                difference_from_base: difference(&computed.value, &result.value)
                    .map_err(|error| within(&label, error))?,
                value: result.value,
                refusals: result.refusals,
                memory: result.memory,
            });
        }
        let examined: BTreeSet<Dimension> = sensitivities.iter().map(|s| s.dimension).collect();
        let pending = supported.iter().copied().filter(|d| !examined.contains(d)).collect();

        let scenarios = vec![base_result, adverse, favorable];
        let adoption = self.adoption(&scenarios, !sensitivities.is_empty())?;
        let input = serde_json::json!({"base": base_value, "scenarios": self});
        Ok(Analysis {
            contract: contract(),
            family: self.family,
            family_contract: family_contract(self.family),
            economic_nature: self.economic_nature.clone(),
            input_hash: canonical_hash(&input)
                .map_err(|_| invalid("Entrada dos cenários não canonicalizável."))?,
            scenarios,
            sensitivities,
            supported_dimensions: supported,
            examined_dimensions: examined.into_iter().collect(),
            pending_dimensions: pending,
            adoption,
        })
    }

    fn adoption(&self, scenarios: &[ScenarioResult], examined: bool) -> Result<Adoption> {
        let mut refusals = BTreeSet::from([AdoptionRefusal::ContractNotQualified]);
        if !examined {
            refusals.insert(AdoptionRefusal::NoSensitivity);
        }
        if self.economic_nature.kind == NatureKind::AutonomousEnterprise {
            refusals.insert(AdoptionRefusal::Part4Required);
        }
        let mut chosen_value = None;
        let mut chosen_scenario_refusals = Vec::new();
        match &self.choice {
            None => {
                refusals.insert(AdoptionRefusal::NoChoice);
            }
            Some(choice) => {
                let chosen = scenarios
                    .iter()
                    .find(|scenario| scenario.role == choice.scenario)
                    .ok_or_else(|| invalid("Cenário escolhido não calculado."))?;
                if !chosen.refusals.is_empty() {
                    refusals.insert(AdoptionRefusal::ChosenScenarioRefused);
                }
                chosen_value = Some(chosen.value.clone());
                chosen_scenario_refusals = chosen.refusals.clone();
            }
        }
        Ok(Adoption {
            choice: self.choice.clone(),
            chosen_value,
            chosen_scenario_refusals,
            adoption_eligible: refusals.is_empty(),
            refusals: refusals.into_iter().collect(),
        })
    }
}
