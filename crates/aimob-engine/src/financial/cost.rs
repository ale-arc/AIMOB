//! Custo de reprodução das benfeitorias (C1, `urban-cost-composition@1.0.0`): fontes, áreas e
//! composição por orçamento ou por CUB.
//!
//! Recuperado de `aimob-privado@85cf6cf5` (`financial/cost.rs` e `financial/cost/composition.rs`)
//! e conferido contra a decisão canônica (#660, seções 1, 2, 4 e 9): orçamento e CUB são caminhos
//! distintos, a fórmula CUB conserva taxas sucessivas e a dedução de fundações diretas só com
//! cobertura demonstrada, o mapa de cobertura não admite omissão nem dupla cobrança, e preço
//! ausente nunca vira zero. O que era do runtime antigo (organização, publicação versionada,
//! recibo de importação, selo de execução) foi refeito para o documento do caso: as fontes são
//! seladas com a revisão.
//!
//! O resultado é só a reprodução R das benfeitorias: terreno não entra nem sai, e R não é o custo
//! de reedição CB, que a depreciação deduz em [`depreciation`] (C2) e o evolutivo soma ao terreno
//! em [`evolutive`] (C3). Nenhuma fonte é qualificada
//! aqui, de modo que a adoção é sempre recusada.
mod budget;
mod coverage;
mod cub;
pub mod depreciation;
pub mod evolutive;

pub use budget::{
    Budget, BudgetDetail, BudgetLine, Incidence, IncidenceRate, LineAmount, RateBase, RateRole,
};
pub use coverage::{CoverageItem, Term, TermState, Treatment};
pub use cub::{
    Additions, AreaKind, AreaLine, CoefficientOrigin, Cub, CubDetail, EquivalentArea, Rates,
    UnitCost,
};

use super::amount::Amount;
use super::citation::{Citation, cited_by};
use super::decimal::{self, Contract};
use crate::{EngineError, factors::source_contract};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

type Result<T> = std::result::Result<T, EngineError>;

/// Máximo de fontes, linhas de preço por fonte e componentes do caso.
pub const MAX_SOURCES: usize = 100;
pub const MAX_ROWS: usize = 20000;
pub const MAX_COMPONENTS: usize = 500;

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

fn protocol() -> Value {
    serde_json::from_str(include_str!("../../../../protocols/urban-cost-composition/1.0.0.json"))
        .expect("bundled cost composition protocol")
}

/// Versão e hash canônico do contrato da composição do custo.
pub fn contract() -> Contract {
    Contract {
        version: "1.0.0".into(),
        sha256: crate::canonical::canonical_hash(&protocol())
            .expect("finite cost composition protocol"),
    }
}

/// Entrada monetária não negativa; o motor recusa custo negativo em vez de corrigi-lo.
fn nonnegative(value: &str, role: &str) -> Result<Decimal> {
    let amount = decimal::parse(value)?;
    if amount < Decimal::ZERO {
        return Err(invalid(&format!("{role} não pode ser negativo.")));
    }
    Ok(amount)
}

/// Moeda do contrato; outra moeda exige contrato próprio.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub enum Currency {
    #[serde(rename = "BRL")]
    Brl,
}

/// Estado de uma declaração: pendente, não aplicável e declarada não são sinônimos.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DeclarationState {
    Declared,
    NotApplicable,
    Pending,
}

/// Declaração profissional com evidências do próprio caso, que o núcleo confere.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Declaration {
    pub state: DeclarationState,
    pub statement: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub evidence_ids: Vec<String>,
}

impl Declaration {
    fn validate(&self) -> Result<()> {
        text(&self.statement, "Cada declaração do custo exige texto de até 4000 caracteres.")?;
        unique_evidence(&self.evidence_ids)
    }

    fn pending(&self) -> bool {
        self.state == DeclarationState::Pending
    }
}

fn unique_evidence(ids: &[String]) -> Result<()> {
    let mut seen = BTreeSet::new();
    if ids.len() > 64 || !ids.iter().all(|id| seen.insert(id)) {
        return Err(invalid("Cada declaração cita no máximo 64 evidências, sem repetição."));
    }
    Ok(())
}

/// Valor publicado ou declarado; o pendente conserva o motivo e nunca é zero.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(tag = "state", rename_all = "snake_case", deny_unknown_fields)]
pub enum Price {
    Declared { value: String },
    Pending { reason: String },
}

impl Price {
    fn amount(&self, role: &str) -> Result<Option<Decimal>> {
        match self {
            Self::Declared { value } => nonnegative(value, role).map(Some),
            Self::Pending { reason } => {
                text(reason, "Valor pendente exige o motivo da pendência.").map(|()| None)
            }
        }
    }
}

/// Localidade da publicação.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Region {
    pub state: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub municipality: Option<String>,
}

/// Linha de preço de um orçamento de referência (serviço, unidade e custo unitário).
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BudgetRow {
    pub id: String,
    pub service_key: String,
    pub code: String,
    pub description: String,
    pub unit: String,
    pub unit_cost: Price,
}

/// Linha de uma publicação CUB: projeto-padrão, padrão construtivo e série, em R$/m² equivalente.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CubRow {
    pub id: String,
    pub standard_project: String,
    pub construction_standard: String,
    pub series: String,
    pub unit_cost: Price,
}

/// Conteúdo da fonte: orçamento e CUB são caminhos distintos, nunca intercambiáveis.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum SourceData {
    Budget { rows: Vec<BudgetRow> },
    Cub { rows: Vec<CubRow> },
}

/// O que a própria publicação inclui ou exclui, distinto da aplicação no componente.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PublicationState {
    Included,
    Excluded,
    Pending,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PublicationCoverage {
    pub key: String,
    pub state: PublicationState,
    pub statement: String,
}

/// Leitura de planilha da qual as linhas da fonte vieram, conferida antes de aplicar.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ImportProvenance {
    pub file_name: String,
    pub sha256: String,
    pub sheet: String,
    pub locale: ImportLocale,
    pub mapping: BTreeMap<String, String>,
    pub justification: String,
}

/// Escrita dos números na planilha: decimal canônico (ponto) ou pt-BR (vírgula, milhar com ponto).
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ImportLocale {
    Canonical,
    PtBr,
}

/// Fonte de custo do caso, com os metadados da publicação original.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Source {
    pub id: String,
    pub title: String,
    pub issuer: String,
    pub publication: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub issued_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub competence: Option<String>,
    /// O que a data ou competência representa; fonte mensal, publicação e data-base são distintas.
    pub date_statement: String,
    pub region: Region,
    pub charge_regime: Declaration,
    pub conditions_of_use: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub evidence_ids: Vec<String>,
    pub data: SourceData,
    pub coverage: Vec<PublicationCoverage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub import: Option<ImportProvenance>,
}

/// Competência mensal `AAAA-MM`.
pub fn competence(value: &str) -> Result<()> {
    if value.len() != 7 || source_contract::date(&format!("{value}-01")).is_err() {
        return Err(invalid("Competência exige mês civil no formato AAAA-MM."));
    }
    Ok(())
}

impl Source {
    fn validate(&self) -> Result<()> {
        for (value, field) in [
            (&self.id, "identificador"),
            (&self.title, "título"),
            (&self.issuer, "emissor"),
            (&self.publication, "publicação original"),
            (&self.date_statement, "significado da data"),
            (&self.region.state, "UF"),
            (&self.conditions_of_use, "condições de uso"),
        ] {
            text(value, &format!("A fonte de custo exige {field}."))?;
        }
        if let Some(date) = &self.issued_at {
            source_contract::date(date)?;
        }
        if let Some(month) = &self.competence {
            competence(month)?;
        }
        self.charge_regime.validate()?;
        unique_evidence(&self.evidence_ids)?;
        let mut keys = BTreeSet::new();
        for item in &self.coverage {
            text(&item.key, "Cobertura da publicação exige chave.")?;
            text(&item.statement, "Cobertura da publicação exige declaração.")?;
            if !keys.insert(&item.key) {
                return Err(invalid("Cobertura da publicação repete uma chave."));
            }
        }
        if let Some(import) = &self.import {
            for value in [&import.file_name, &import.sheet, &import.justification] {
                text(value, "A importação aplicada exige arquivo, planilha e justificativa.")?;
            }
            if !source_contract::valid_hash(&import.sha256) || import.mapping.is_empty() {
                return Err(invalid("A importação aplicada exige SHA-256 e mapeamento explícito."));
            }
        }
        let mut ids = BTreeSet::new();
        match &self.data {
            SourceData::Budget { rows } => {
                bounded_rows(rows.len())?;
                for row in rows {
                    for value in [&row.id, &row.service_key, &row.description, &row.unit] {
                        text(value, "Linha de orçamento exige id, serviço, descrição e unidade.")?;
                    }
                    if !ids.insert(&row.id) {
                        return Err(invalid("Linha de preço repetida na fonte."));
                    }
                    row.unit_cost.amount("O custo unitário")?;
                }
            }
            SourceData::Cub { rows } => {
                bounded_rows(rows.len())?;
                for row in rows {
                    for value in
                        [&row.id, &row.standard_project, &row.construction_standard, &row.series]
                    {
                        text(value, "Linha CUB exige id, projeto-padrão, padrão e série.")?;
                    }
                    if !ids.insert(&row.id) {
                        return Err(invalid("Linha de preço repetida na fonte."));
                    }
                    row.unit_cost.amount("O CUB")?;
                }
            }
        }
        Ok(())
    }

    fn publication(&self, key: &str) -> Option<PublicationState> {
        self.coverage.iter().find(|item| item.key == key).map(|item| item.state)
    }
}

fn bounded_rows(count: usize) -> Result<()> {
    if count == 0 || count > MAX_ROWS {
        return Err(invalid("A fonte exige de 1 a 20000 linhas de preço identificadas."));
    }
    Ok(())
}

/// Componente (benfeitoria ou grupo homogêneo) e o caminho de quantificação escolhido para ele.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(tag = "method", rename_all = "snake_case")]
pub enum Component {
    Budget(Budget),
    Cub(Box<Cub>),
}

impl Component {
    fn id(&self) -> &str {
        match self {
            Self::Budget(budget) => &budget.id,
            Self::Cub(cub) => &cub.id,
        }
    }

    fn scope_keys(&self) -> &[String] {
        match self {
            Self::Budget(budget) => &budget.scope_keys,
            Self::Cub(cub) => &cub.scope_keys,
        }
    }
}

/// Composição do custo de reprodução das benfeitorias declarada no caso. Terreno não é entrada.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Composition {
    pub currency: Currency,
    pub base_date: String,
    pub sources: Vec<Source>,
    pub components: Vec<Component>,
}

/// Motivo pelo qual a reprodução não pode ser adotada; independente de o valor ter saído.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Refusal {
    /// Contrato e família sem qualificação executável.
    ContractNotQualified,
    /// Nenhuma fonte de custo do caso está qualificada.
    SourcesNotQualified,
    /// Premissa material pendente.
    PendingPremises,
    /// Item do mapa de cobertura pendente.
    CoveragePending,
    /// Dedução de fundações diretas sem cobertura demonstrada na publicação.
    FoundationDeductionUnreconciled,
    /// Algum componente não tem reprodução calculável.
    ReproductionUnavailable,
    /// A reprodução R não é o custo de reedição CB; a depreciação é da C2.
    ReproductionIsNotReedition,
}

/// Passo de uma taxa sucessiva: base, taxa e resultado.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Stage {
    pub role: String,
    pub base: String,
    pub rate: String,
    pub before: String,
    pub after: String,
}

/// Reprodução de um componente, com a memória do caminho escolhido.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComponentReproduction {
    pub id: String,
    pub designation: String,
    pub scope_keys: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub budget: Option<BudgetDetail>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cub: Option<CubDetail>,
    pub coverage: Vec<CoverageItem>,
    /// Ausente quando algum preço, parcela, área ou taxa está pendente; nunca zero imputado.
    pub reproduction: Option<Amount>,
}

/// Reprodução conferida. Não qualifica fontes, família ou caso e não habilita adoção.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Reproduction {
    pub contract: Contract,
    pub arithmetic: Contract,
    pub currency: Currency,
    pub base_date: String,
    /// Sempre `improvements_only`: terreno não integra a quantificação das benfeitorias.
    pub scope: String,
    pub components: Vec<ComponentReproduction>,
    pub total: Option<Amount>,
    /// Total em duas casas menos a soma das parcelas apresentadas em duas casas.
    pub rounding_adjustment: Option<String>,
    pub pending_premises: Vec<String>,
    pub refusals: Vec<Refusal>,
    pub adoption_eligible: bool,
}

/// Papel do item precificado: componente da reprodução ou orçamento de recomposição (C2).
#[derive(Clone, Copy)]
enum ItemRole {
    Component,
    Recomposition,
}

/// Item precificado, que nomeia as próprias premissas pendentes e recusas.
#[derive(Clone, Copy)]
struct PricedItem<'a> {
    role: ItemRole,
    id: &'a str,
}

impl PricedItem<'_> {
    /// Caminho de uma premissa do item: `component:{id}:…` ou `recomposition:{id}:…`.
    fn premise(self, field: &str) -> String {
        let role = match self.role {
            ItemRole::Component => "component",
            ItemRole::Recomposition => "recomposition",
        };
        format!("{role}:{}:{field}", self.id)
    }

    /// Complemento do item numa mensagem de recusa.
    fn possessive(self) -> String {
        match self.role {
            ItemRole::Component => format!("do componente {}", self.id),
            ItemRole::Recomposition => format!("da recomposição {}", self.id),
        }
    }
}

/// Estado compartilhado na conferência: fontes do caso e pendências encontradas.
pub(crate) struct Context<'a> {
    sources: BTreeMap<&'a str, &'a Source>,
    pending: Vec<String>,
    coverage_pending: bool,
    unreconciled: bool,
}

impl<'a> Context<'a> {
    fn source(&self, id: &str) -> Result<&'a Source> {
        self.sources
            .get(id)
            .copied()
            .ok_or_else(|| invalid("O componente cita fonte que não está no caso."))
    }

    fn pending_if(&mut self, pending: bool, path: impl FnOnce() -> String) {
        if pending {
            self.pending.push(path());
        }
    }

    /// Preço de uma linha citada; pendente entra nas premissas pendentes do caso.
    fn price(&mut self, source: &Source, row: &str, price: &Price) -> Result<Option<Decimal>> {
        let amount = price.amount("O custo unitário")?;
        self.pending_if(amount.is_none(), || format!("source:{}:row:{row}", source.id));
        Ok(amount)
    }
}

/// Soma de valores todos disponíveis, ou indisponível.
fn total<I: IntoIterator<Item = Option<Decimal>>>(values: I) -> Result<Option<Decimal>> {
    let mut sum = Some(Decimal::ZERO);
    for value in values {
        sum = match (sum, value) {
            (Some(left), Some(right)) => Some(decimal::add(left, right)?),
            _ => None,
        };
    }
    Ok(sum)
}

impl Composition {
    /// Todas as evidências citadas e a fonte ou o componente que as cita, para que o núcleo
    /// confira que são do próprio caso.
    pub fn citations(&self) -> impl Iterator<Item = Citation<'_>> {
        let sources = self.sources.iter().flat_map(|source| {
            cited_by(
                format!("source:{}", source.id),
                source.evidence_ids.iter().chain(&source.charge_regime.evidence_ids),
            )
        });
        let components = self.components.iter().flat_map(|component| {
            let (id, ids) = match component {
                Component::Budget(budget) => (&budget.id, budget.evidence_ids()),
                Component::Cub(cub) => (&cub.id, cub.evidence_ids()),
            };
            cited_by(format!("component:{id}"), ids)
        });
        sources.chain(components)
    }

    /// Fontes do caso conferidas, prontas para precificar componentes de orçamento ou CUB.
    pub(crate) fn context(&self) -> Result<Context<'_>> {
        source_contract::date(&self.base_date)?;
        if self.sources.len() > MAX_SOURCES {
            return Err(invalid("Declare no máximo 100 fontes de custo."));
        }
        let mut context = Context {
            sources: BTreeMap::new(),
            pending: Vec::new(),
            coverage_pending: false,
            unreconciled: false,
        };
        for source in &self.sources {
            source.validate()?;
            if context.sources.insert(&source.id, source).is_some() {
                return Err(invalid("Fonte de custo repetida no caso."));
            }
            context.pending_if(source.charge_regime.pending(), || {
                format!("source:{}:chargeRegime", source.id)
            });
        }
        Ok(context)
    }

    /// Confere fontes, escopo e cobertura e compõe a reprodução; recusa em vez de imputar zero.
    pub fn reproduce(&self) -> Result<Reproduction> {
        if self.components.is_empty() || self.components.len() > MAX_COMPONENTS {
            return Err(invalid("A composição exige de 1 a 500 componentes identificados."));
        }
        let mut context = self.context()?;
        let mut ids = BTreeSet::new();
        let mut scopes = BTreeSet::new();
        for component in &self.components {
            text(component.id(), "Componente exige identificador.")?;
            if !ids.insert(component.id()) {
                return Err(invalid("Componente repetido."));
            }
            let keys = component.scope_keys();
            if keys.is_empty() {
                return Err(invalid("Componente exige escopo identificado."));
            }
            for key in keys {
                text(key, "Chave de escopo vazia.")?;
                if !scopes.insert(key) {
                    return Err(invalid(
                        "O mesmo escopo em dois componentes contaria o serviço duas vezes.",
                    ));
                }
            }
        }
        let mut components = Vec::with_capacity(self.components.len());
        for component in &self.components {
            components.push(match component {
                Component::Budget(budget) => budget.reproduce(ItemRole::Component, &mut context)?,
                Component::Cub(cub) => cub.reproduce(&mut context)?,
            });
        }
        let values = components
            .iter()
            .map(|item| item.reproduction.as_ref().map(|amount| decimal::parse(&amount.exact)))
            .map(Option::transpose)
            .collect::<Result<Vec<_>>>()?;
        let sum = total(values.iter().copied())?;
        let rounding = match sum {
            Some(sum) => {
                let shown = total(components.iter().map(|item| {
                    item.reproduction
                        .as_ref()
                        .and_then(|amount| decimal::parse(&amount.display2).ok())
                }))?
                .ok_or_else(|| invalid("Parcela apresentada sem duas casas."))?;
                let adjustment = decimal::sub(decimal::parse(&decimal::money2(sum)?)?, shown)?;
                Some(decimal::money2(adjustment)?)
            }
            None => None,
        };
        let mut refusals = vec![Refusal::ContractNotQualified, Refusal::SourcesNotQualified];
        if !context.pending.is_empty() {
            refusals.push(Refusal::PendingPremises);
        }
        if context.coverage_pending {
            refusals.push(Refusal::CoveragePending);
        }
        if context.unreconciled {
            refusals.push(Refusal::FoundationDeductionUnreconciled);
        }
        if sum.is_none() {
            refusals.push(Refusal::ReproductionUnavailable);
        }
        refusals.push(Refusal::ReproductionIsNotReedition);
        Ok(Reproduction {
            contract: contract(),
            arithmetic: decimal::contract(),
            currency: self.currency,
            base_date: self.base_date.clone(),
            scope: "improvements_only".into(),
            components,
            total: sum.map(Amount::of).transpose()?,
            rounding_adjustment: rounding,
            pending_premises: context.pending,
            refusals,
            adoption_eligible: false,
        })
    }
}
