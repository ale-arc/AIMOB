//! Cenários, sensibilidades, escolha e laudo da renda e do involutivo (R5,
//! `urban-income-scenarios@1.0.0`).
//!
//! A declaração dos cenários é parte do documento: cada alteração é uma nova revisão selada, e as
//! revisões anteriores ficam como estão, com a análise reproduzível a partir delas. O base é a
//! própria declaração da família no caso (R2, R3 ou R4), nunca uma cópia. O núcleo confere a
//! data-base do caso e as evidências citadas por todas as premissas; o motor calcula, compara e
//! avalia a escolha. O laudo é o DOCX da análise de uma revisão selada, com os selos do documento
//! e do resultado; nada é gravado além da revisão.

use crate::{
    CoreError, Result, domain::Document, income_schedule::bind_to_case, models::AppraisalRevision,
    service::ENGINE_VERSION,
};
use aimob_engine::canonical::canonical_hash;
/// Tipos do contrato, reexportados para os adapters de transporte.
pub use aimob_engine::financial::income::scenarios::{Analysis, Family, Premises, Scenarios};
use aimob_engine::report::income_scenarios_document::{self as report, ASSEMBLY_VERSION};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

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

/// Confere os cenários contra o caso e calcula a análise.
pub fn analyze(document: &Document, scenarios: &Scenarios) -> Result<Analysis> {
    let base = base(document, scenarios.family)?;
    bind_to_case(
        document,
        base.monetary_basis(),
        base.sources().into_iter().chain(scenarios.sources()),
    )?;
    scenarios.analyze(&base).map_err(|error| CoreError::invalid(error.to_string()))
}

/// Valida os cenários do documento, quando houver, antes de gravar a revisão.
pub fn validate(document: &Document) -> Result<()> {
    document.income_scenarios.as_ref().map(|item| analyze(document, item)).transpose()?;
    Ok(())
}

/// Análise de uma revisão; recusa quando o caso não declara cenários.
pub fn analysis(document: &Document) -> Result<Analysis> {
    let scenarios = document.income_scenarios.as_ref().ok_or_else(|| {
        CoreError::invalid("Declare os cenários base, adverso e favorável da renda.")
    })?;
    analyze(document, scenarios)
}

/// Análise de uma revisão selada com as identidades e os selos que o laudo transcreve.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScenarioReport {
    pub assembly_version: String,
    /// `evidence_draft` enquanto a escolha tiver recusas; `adoption_record` sem nenhuma.
    pub state: String,
    pub appraisal_id: Uuid,
    pub revision: i32,
    pub document_hash: String,
    pub engine_version: String,
    pub analysis: Analysis,
    /// Hash canônico da análise.
    pub result_hash: String,
}

/// Monta a análise selada de uma revisão já conferida pela leitura selada.
pub fn report(revision: &AppraisalRevision) -> Result<ScenarioReport> {
    let analysis = analysis(&revision.document)?;
    let result_hash = canonical_hash(&serde_json::to_value(&analysis)?)
        .map_err(|_| CoreError::invalid("Análise de cenários não canonicalizável."))?;
    Ok(ScenarioReport {
        assembly_version: ASSEMBLY_VERSION.into(),
        state: report::state_of(&analysis).into(),
        appraisal_id: revision.appraisal_id,
        revision: revision.revision,
        document_hash: revision.document_hash.clone(),
        engine_version: ENGINE_VERSION.into(),
        analysis,
        result_hash,
    })
}

/// DOCX determinístico do laudo de cenários de uma revisão selada.
pub fn docx(revision: &AppraisalRevision) -> Result<Vec<u8>> {
    let wire = serde_json::to_value(report(revision)?)?;
    report::render(&wire).map_err(|error| CoreError::invalid(error.to_string()))
}
