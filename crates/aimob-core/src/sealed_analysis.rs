//! Análise de uma revisão selada com as identidades e os selos que o laudo transcreve. Comum aos
//! cenários de renda (R5), à reedição (C2) e ao evolutivo (C3): nada é gravado, e o mesmo
//! documento selado refaz a mesma análise, o mesmo selo e os mesmos bytes do DOCX.

use crate::{CoreError, Result, models::AppraisalRevision, service::ENGINE_VERSION};
use aimob_engine::{EngineError, canonical::canonical_hash, report::sealed_analysis::Reportable};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SealedAnalysis<T> {
    pub assembly_version: String,
    /// `evidence_draft` enquanto a análise tiver recusas; `adoption_record` sem nenhuma.
    pub state: String,
    pub appraisal_id: Uuid,
    pub revision: i32,
    pub document_hash: String,
    pub engine_version: String,
    pub analysis: T,
    /// Hash canônico da análise.
    pub result_hash: String,
}

impl<T: Reportable + Serialize> SealedAnalysis<T> {
    /// Sela a análise de uma revisão já conferida pela leitura selada.
    pub fn of(revision: &AppraisalRevision, analysis: T) -> Result<Self> {
        let result_hash = canonical_hash(&serde_json::to_value(&analysis)?)
            .map_err(|_| CoreError::invalid("Análise não canonicalizável."))?;
        Ok(Self {
            assembly_version: T::ASSEMBLY_VERSION.into(),
            state: analysis.state().into(),
            appraisal_id: revision.appraisal_id,
            revision: revision.revision,
            document_hash: revision.document_hash.clone(),
            engine_version: ENGINE_VERSION.into(),
            analysis,
            result_hash,
        })
    }

    /// DOCX determinístico pelo laudo `render`, que confere os selos antes de escrever.
    pub fn docx(
        &self,
        render: impl FnOnce(&Value) -> std::result::Result<Vec<u8>, EngineError>,
    ) -> Result<Vec<u8>> {
        render(&serde_json::to_value(self)?).map_err(|error| CoreError::invalid(error.to_string()))
    }
}
