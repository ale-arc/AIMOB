//! Cenários, sensibilidades, escolha e laudo da renda e do involutivo (R5,
//! `urban-income-scenarios@1.0.0`).
//!
//! A declaração dos cenários é parte do documento: cada alteração é uma nova revisão selada, e as
//! revisões anteriores ficam como estão, com a análise reproduzível a partir delas. O base é a
//! própria declaração da família no caso (R2, R3 ou R4), nunca uma cópia. O núcleo confere a
//! data-base do caso e as evidências citadas por todas as premissas; o motor calcula, compara e
//! avalia a escolha. A gravação confere a forma sem calcular a análise; quem calcula é a consulta.
//! O laudo é o DOCX da análise de uma revisão selada, com os selos do documento e do resultado;
//! nada é gravado além da revisão.

use crate::{
    CoreError, Result, domain::Document, income_schedule::bind_to_case, models::AppraisalRevision,
    sealed_analysis::SealedAnalysis,
};
/// Tipos do contrato, reexportados para os adapters de transporte.
pub use aimob_engine::financial::income::scenarios::{Analysis, Family, Premises, Scenarios};
use aimob_engine::report::income_scenarios_document;

/// Premissas do cenário base: a declaração da família no próprio caso.
fn base(document: &Document, family: Family) -> Result<Premises> {
    let missing = |what: &str| {
        CoreError::invalid(format!(
            "Os cenários partem da {what} declarada no caso; declare-a primeiro."
        ))
    };
    Ok(match family {
        Family::Capitalization => Premises::Capitalization {
            capitalization: Box::new(
                document
                    .income_capitalization
                    .clone()
                    .ok_or_else(|| missing("capitalização da renda"))?,
            ),
        },
        Family::Dcf => Premises::Dcf {
            schedule: Box::new(
                document.income_schedule.clone().ok_or_else(|| missing("renda em cronograma"))?,
            ),
            dcf: Box::new(
                document.income_dcf.clone().ok_or_else(|| missing("renda descontada (DCF)"))?,
            ),
        },
        Family::Involutive => Premises::Involutive {
            involutive: Box::new(
                document.involutive.clone().ok_or_else(|| missing("premissa do involutivo"))?,
            ),
        },
    })
}

/// Base dos cenários, com a data-base e as evidências de todas as premissas conferidas contra o
/// caso.
fn bound_base(document: &Document, scenarios: &Scenarios) -> Result<Premises> {
    let base = base(document, scenarios.family)?;
    bind_to_case(
        document,
        base.monetary_basis(),
        base.sources()
            .into_iter()
            .chain([("economicNature".to_string(), &scenarios.economic_nature.source)]),
    )?;
    for (label, premises) in scenarios.labeled_premises() {
        bind_to_case(document, base.monetary_basis(), premises.sources())
            .map_err(|error| CoreError::invalid(format!("{label}: {error}")))?;
    }
    Ok(base)
}

/// Valida os cenários do documento, quando houver, antes de gravar a revisão. Não desconta: a
/// recusa que depende de um valor calculado aparece em [`analysis`].
pub fn validate(document: &Document) -> Result<()> {
    let Some(scenarios) = &document.income_scenarios else { return Ok(()) };
    let base = bound_base(document, scenarios)?;
    scenarios.check(&base).map_err(|error| CoreError::invalid(error.to_string()))
}

/// Análise de uma revisão; recusa quando o caso não declara cenários.
pub fn analysis(document: &Document) -> Result<Analysis> {
    let scenarios = document.income_scenarios.as_ref().ok_or_else(|| {
        CoreError::invalid("Declare os cenários base, adverso e favorável da renda.")
    })?;
    let base = bound_base(document, scenarios)?;
    scenarios.analyze(&base).map_err(|error| CoreError::invalid(error.to_string()))
}

/// Análise dos cenários com os selos da revisão.
pub type ScenarioReport = SealedAnalysis<Analysis>;

/// Monta a análise selada de uma revisão já conferida pela leitura selada.
pub fn report(revision: &AppraisalRevision) -> Result<ScenarioReport> {
    SealedAnalysis::of(revision, analysis(&revision.document)?)
}

/// DOCX determinístico do laudo de cenários de uma revisão selada.
pub fn docx(revision: &AppraisalRevision) -> Result<Vec<u8>> {
    report(revision)?.docx(income_scenarios_document::render)
}
