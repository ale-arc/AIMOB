//! Leitura selada (ADR 0049): o único caminho do registro bruto ao registro do domínio.
//!
//! O repositório do dono devolve um **registro bruto**: o que leu e o selo gravado, sem
//! conferir nada. O domínio não alcança o conteúdo de um registro bruto; só a conferência
//! deste módulo o entrega, depois de recalcular o hash e compará-lo com o selo gravado. O mesmo
//! [`seal`] que confere aqui é o que sela na escrita, para que selar e conferir não se afastem.
//!
//! A leitura confere só o selo do próprio registro. O vínculo com outro registro (decisão ao
//! cálculo congelado, enquadramento à execução) é regra do dono do vínculo.

use crate::{
    CoreError, Result,
    domain::Document,
    factor_sources::{SourceListItem, SourceRecord, Withdrawal},
    models::{
        Appraisal, AppraisalHistoryItem, AppraisalListItem, AppraisalRevision, Execution,
        ExecutionMethod, ExecutionStatus, FrozenCalculation, SealedListItem,
    },
};
use aimob_engine::{canonical::canonical_hash, factors::source_contract::SourceVersion};
use serde_json::Value;
use uuid::Uuid;

mod factors;
mod judgments;
pub use factors::{RawFact, RawFactorDocument};
pub use judgments::{RawDecision, RawFramingReview};

/// Selo de um corpo: o hash canônico do conteúdo, independente da ordem das chaves. É a única
/// definição de selo dos registros lidos aqui, usada ao gravar e ao conferir.
pub fn seal(body: &Value) -> Result<String> {
    canonical_hash(body).map_err(|error| CoreError::invalid(error.to_string()))
}

/// Recalcula o selo de `body` e recusa o conteúdo que não corresponde ao selo gravado.
fn confer(body: &Value, recorded: Option<&str>, divergent: &str) -> Result<()> {
    let computed = seal(body).map_err(|_| CoreError::integrity(divergent))?;
    if recorded != Some(computed.as_str()) {
        return Err(CoreError::integrity(divergent));
    }
    Ok(())
}

/// Confere o selo do resultado de uma execução concluída; é a conferência que o reconhecimento
/// do resultado (`crate::methods::recognize`) aplica antes de decodificá-lo.
pub(crate) fn confer_result(wire: &Value, result_hash: Option<&str>) -> Result<()> {
    confer(wire, result_hash, "O resultado não corresponde ao hash da execução.")
}

/// Corpo selado do documento de uma avaliação e de cada revisão dela: o JSON do documento, como
/// é gravado. Devolve o corpo e o selo; é o que a escrita de uma revisão grava e o que a leitura
/// confere.
pub fn seal_document(document: &Document) -> Result<(Value, String)> {
    let body = serde_json::to_value(document)?;
    let hash = seal(&body)?;
    Ok((body, hash))
}

/// Confere o documento gravado contra o selo e o decodifica.
fn confer_document(body: Value, recorded: &str, divergent: &str) -> Result<Document> {
    confer(&body, Some(recorded), divergent)?;
    serde_json::from_value(body).map_err(|_| CoreError::integrity(divergent))
}

/// Registro bruto da avaliação, com o documento corrente como foi gravado.
#[derive(Debug)]
pub struct RawAppraisal {
    id: Uuid,
    document: Value,
    revision: i32,
    document_hash: String,
    created_at: String,
    updated_at: String,
}

impl RawAppraisal {
    /// Embala o registro lido pelo adapter; o adapter não confere nada.
    pub fn new(
        id: Uuid,
        document: Value,
        revision: i32,
        document_hash: String,
        created_at: String,
        updated_at: String,
    ) -> Self {
        Self { id, document, revision, document_hash, created_at, updated_at }
    }

    /// Leitura selada da **avaliação**: confere o documento corrente contra o selo gravado.
    pub fn verify(self) -> Result<Appraisal> {
        let divergent = "Integridade da avaliação divergente do selo.";
        let document = confer_document(self.document, &self.document_hash, divergent)?;
        Ok(Appraisal {
            id: self.id,
            sample_hash: document.active_sample_hash(),
            document,
            revision: self.revision,
            document_hash: self.document_hash,
            created_at: self.created_at,
            updated_at: self.updated_at,
        })
    }

    /// Leitura selada da avaliação **como item de lista**: a divergência do selo vira incidente
    /// de integridade com a identidade e o motivo, sem o conteúdo lido; os demais erros sobem.
    pub fn verify_listed(self) -> Result<AppraisalListItem> {
        let appraisal_id = self.id;
        listed(
            self.verify(),
            |appraisal| AppraisalListItem::Verified { appraisal: Box::new(appraisal) },
            |reason| AppraisalListItem::IntegrityIncident { appraisal_id, reason },
        )
    }
}

/// Leitura selada de um **item de lista**: a divergência do selo vira o incidente que
/// `incident` monta só com o motivo, para que um item não derrube a lista; os demais erros sobem.
fn listed<T, Item>(
    read: Result<T>,
    verified: impl FnOnce(T) -> Item,
    incident: impl FnOnce(String) -> Item,
) -> Result<Item> {
    match read {
        Ok(record) => Ok(verified(record)),
        Err(CoreError::Integrity(reason)) => Ok(incident(reason)),
        Err(other) => Err(other),
    }
}

/// Item de lista de um registro identificado só pelo `id`: o conferido ou o incidente dele.
pub(crate) fn listed_record<T>(id: Uuid, read: Result<T>) -> Result<SealedListItem<T>> {
    listed(
        read,
        |record| SealedListItem::Verified { record: Box::new(record) },
        |reason| SealedListItem::IntegrityIncident { id, reason },
    )
}

/// Leitura da base de um registro já gravado (a decisão do laudo, o cálculo da memória, a revisão da
/// execução). O registro só foi gravado sobre uma base que existia e era válida, então a que hoje
/// falta ou é recusada como inválida diverge dele; `divergent` diz qual é a base.
pub(crate) fn sealed_basis<T>(divergent: &str, read: Result<T>) -> Result<T> {
    read.map_err(|error| match error {
        CoreError::Invalid(reason) | CoreError::NotFound(reason) => {
            CoreError::Integrity(format!("{divergent} {reason}"))
        }
        other => other,
    })
}

/// Nomeia a execução na recusa por divergência, para quem lê várias saber qual é a divergente.
pub(crate) fn naming_execution<T>(id: Uuid, method: ExecutionMethod, read: Result<T>) -> Result<T> {
    let kind = match method {
        ExecutionMethod::Regression => "regressão",
        ExecutionMethod::ModelSearch => "busca de modelos",
        ExecutionMethod::Factors => "fatores",
    };
    read.map_err(|error| match error {
        CoreError::Integrity(reason) => {
            CoreError::Integrity(format!("Execução {id} ({kind}) divergente do selo. {reason}"))
        }
        other => other,
    })
}

/// Registro bruto de uma revisão imutável da avaliação, com o documento como foi gravado.
#[derive(Debug)]
pub struct RawAppraisalRevision {
    appraisal_id: Uuid,
    revision: i32,
    document: Value,
    document_hash: String,
    justification: String,
    created_at: String,
}

impl RawAppraisalRevision {
    /// Embala o registro lido pelo adapter; o adapter não confere nada.
    pub fn new(
        appraisal_id: Uuid,
        revision: i32,
        document: Value,
        document_hash: String,
        justification: String,
        created_at: String,
    ) -> Self {
        Self { appraisal_id, revision, document, document_hash, justification, created_at }
    }

    /// Leitura selada da **revisão**: confere o documento daquela revisão contra o seu selo.
    pub fn verify(self) -> Result<AppraisalRevision> {
        let divergent = format!("Integridade da revisão {} divergente do selo.", self.revision);
        let document = confer_document(self.document, &self.document_hash, &divergent)?;
        Ok(AppraisalRevision {
            appraisal_id: self.appraisal_id,
            revision: self.revision,
            document,
            document_hash: self.document_hash,
            justification: self.justification,
            created_at: self.created_at,
        })
    }

    /// Leitura selada da revisão **como item do histórico**: a divergência do selo vira incidente
    /// com o número da revisão e o motivo, sem o conteúdo lido; os demais erros sobem.
    pub fn verify_listed(self) -> Result<AppraisalHistoryItem> {
        let revision = self.revision;
        listed(
            self.verify(),
            |verified| AppraisalHistoryItem::Verified(Box::new(verified)),
            |reason| AppraisalHistoryItem::IntegrityIncident { revision, reason },
        )
    }
}

/// Registro bruto de uma execução, sem payload, como o repositório do dono o leu.
#[derive(Debug)]
pub struct RawExecution(Execution);

impl RawExecution {
    /// Embala o registro lido pelo adapter; o adapter não confere nada.
    pub fn new(execution: Execution) -> Self {
        Self(execution)
    }

    /// Leitura selada da **execução**: confere o selo do resultado quando concluída. Entrada e
    /// snapshot não são lidos aqui; quem precisa deles lê o cálculo congelado.
    pub fn verify(self) -> Result<Execution> {
        if self.0.status == ExecutionStatus::Completed {
            let divergent = "O resultado selado não corresponde ao método da execução.";
            sealed_basis(divergent, self.0.method_result())?;
        }
        Ok(self.0)
    }

    /// Leitura selada da execução **como parte de um conjunto** do qual se deriva uma regra: a
    /// recusa nomeia a execução divergente.
    pub fn verify_named(self) -> Result<Execution> {
        naming_execution(self.0.id, self.0.method, self.verify())
    }

    /// Leitura selada da execução **como item de lista**. `complete` é o resto da leitura, que
    /// pode abrir outro registro selado (a revisão em que a execução rodou): a divergência de
    /// qualquer dos dois vira incidente desta execução; os demais erros sobem.
    pub fn verify_listed(
        self,
        complete: impl FnOnce(Execution) -> Result<Execution>,
    ) -> Result<SealedListItem<Execution>> {
        listed_record(self.0.id, self.verify().and_then(complete))
    }
}

/// Registro bruto de uma execução com a entrada e o snapshot gravados.
#[derive(Debug)]
pub struct RawExecutionPayload {
    execution: Execution,
    input: Value,
    snapshot: Value,
}

impl RawExecutionPayload {
    /// Embala o registro e o payload lidos pelo adapter; o adapter não confere nada.
    pub fn new(execution: Execution, input: Value, snapshot: Value) -> Self {
        Self { execution, input, snapshot }
    }

    /// Leitura selada do **cálculo congelado**: confere entrada, snapshot e resultado. Só uma
    /// execução concluída tem cálculo congelado.
    pub fn verify(self) -> Result<FrozenCalculation> {
        let recognized = self.execution.method_result()?;
        let divergent = "Entrada ou snapshot divergente do selo da execução.";
        confer(&self.input, Some(&self.execution.input_hash), divergent)?;
        confer(&self.snapshot, Some(&self.execution.snapshot_hash), divergent)?;
        let document: Document = serde_json::from_value(self.snapshot["document"].clone())?;
        Ok(FrozenCalculation {
            execution: self.execution,
            input: self.input,
            snapshot: self.snapshot,
            document,
            recognized,
        })
    }
}

/// Registro bruto de uma fonte de fator: o cabeçalho e cada publicação e retirada, ainda em JSON,
/// com o selo gravado ao lado do corpo, como o repositório do dono os leu.
#[derive(Debug)]
pub struct RawFactorSource {
    source: SourceRecord,
    versions: Vec<(Value, String)>,
    withdrawals: Vec<(Value, String)>,
}

impl RawFactorSource {
    /// Embala a fonte lida pelo adapter: `source` traz só o cabeçalho, e cada item vem com o selo
    /// da sua coluna. O adapter não confere nada.
    pub fn new(
        source: SourceRecord,
        versions: Vec<(Value, String)>,
        withdrawals: Vec<(Value, String)>,
    ) -> Self {
        Self { source, versions, withdrawals }
    }

    /// Leitura selada da **fonte de fator**: recalcula o selo de cada publicação e de cada
    /// retirada. Um item divergente recusa a fonte inteira.
    pub fn verify(self) -> Result<SourceRecord> {
        let Self { mut source, versions, withdrawals } = self;
        source.versions = versions
            .into_iter()
            .map(|(body, recorded)| {
                let divergent = "Publicação da fonte diverge do seu selo.";
                let publication: SourceVersion = decode_item(body, divergent)?;
                confer_item(&publication.publication(), &publication.hash, &recorded, divergent)?;
                Ok(publication)
            })
            .collect::<Result<_>>()?;
        source.withdrawals = withdrawals
            .into_iter()
            .map(|(body, recorded)| {
                let divergent = "Retirada da fonte diverge do seu selo.";
                let act: Withdrawal = decode_item(body, divergent)?;
                confer_item(&act.body(), &act.hash, &recorded, divergent)?;
                Ok(act)
            })
            .collect::<Result<_>>()?;
        Ok(source)
    }

    /// Leitura selada da fonte **como item de lista**: a divergência de um item vira incidente
    /// com a identidade, a última versão e o motivo, sem o conteúdo lido; os demais erros sobem.
    /// A versão é a contagem das publicações, numeradas em sequência a partir de 1: o número
    /// gravado no corpo pode ser justamente o que foi adulterado.
    pub fn verify_listed(self) -> Result<SourceListItem> {
        let id = self.source.id;
        let version = u32::try_from(self.versions.len())
            .map_err(|_| CoreError::invalid("Fonte com versões demais."))?;
        listed(
            self.verify(),
            |record| SourceListItem::Verified { record: Box::new(record) },
            |reason| SourceListItem::IntegrityIncident { id, version, reason },
        )
    }
}

/// Decodifica o corpo de um item; forma que o tipo não reconhece é divergência, não outro erro.
fn decode_item<T: serde::de::DeserializeOwned>(body: Value, divergent: &str) -> Result<T> {
    serde_json::from_value(body).map_err(|_| CoreError::integrity(divergent))
}

/// Confere um item que carrega o selo no próprio corpo e na coluna ao lado: os dois precisam
/// coincidir com o selo recalculado.
fn confer_item(body: &Value, carried: &str, recorded: &str, divergent: &str) -> Result<()> {
    if carried != recorded {
        return Err(CoreError::integrity(divergent));
    }
    confer(body, Some(recorded), divergent)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use uuid::Uuid;

    fn execution(input: &Value, snapshot: &Value) -> Execution {
        Execution {
            id: Uuid::nil(),
            appraisal_id: Uuid::nil(),
            revision: 1,
            method: ExecutionMethod::Regression,
            status: ExecutionStatus::Failed,
            input_hash: seal(input).unwrap(),
            snapshot_hash: seal(snapshot).unwrap(),
            engine_version: "teste".into(),
            result: None,
            result_hash: None,
            error: Some("falhou".into()),
            created_at: "2026-12-11T00:00:00Z".into(),
            completed_at: None,
            conversions: Vec::new(),
            sign_checks: Vec::new(),
        }
    }

    #[test]
    fn key_order_is_storage_form_not_tampering() {
        let written = json!({"a": 1, "b": {"c": [1, 2], "d": "x"}});
        let reread: Value =
            serde_json::from_str(r#"{"b": {"d": "x", "c": [1, 2]}, "a": 1}"#).unwrap();
        assert!(confer(&reread, Some(&seal(&written).unwrap()), "divergente").is_ok());
    }

    #[test]
    fn extra_missing_or_changed_field_is_refused() {
        let written = json!({"a": 1, "b": 2});
        let recorded = seal(&written).unwrap();
        for read in [json!({"a": 1, "b": 2, "c": 3}), json!({"a": 1}), json!({"a": 1, "b": 3})] {
            assert!(matches!(
                confer(&read, Some(&recorded), "divergente"),
                Err(CoreError::Integrity(_))
            ));
        }
        assert!(matches!(confer(&written, None, "divergente"), Err(CoreError::Integrity(_))));
    }

    #[test]
    fn execution_read_does_not_need_the_payload() {
        let input = json!({"rows": []});
        let snapshot = json!({"document": {}});
        let failed = execution(&input, &snapshot);
        assert!(RawExecution::new(failed.clone()).verify().is_ok());
        // Só execução concluída tem cálculo congelado.
        assert!(matches!(
            RawExecutionPayload::new(failed, input, snapshot).verify(),
            Err(CoreError::Invalid(_))
        ));
    }

    fn source(acts: Vec<(Withdrawal, String)>) -> Result<SourceRecord> {
        let acts = acts
            .into_iter()
            .map(|(act, seal)| (serde_json::to_value(act).expect("ato em JSON"), seal))
            .collect();
        use aimob_engine::factors::source_contract::Scope;
        let header = SourceRecord {
            id: Uuid::nil(),
            scope: Scope::Organization,
            appraisal_id: None,
            created_at: "2026-12-11T00:00:00Z".into(),
            versions: Vec::new(),
            withdrawals: Vec::new(),
        };
        RawFactorSource::new(header, vec![], acts).verify()
    }

    #[test]
    fn withdrawal_seal_must_match_body_and_column() {
        let act = crate::factor_sources::withdrawal(Uuid::nil(), "Fonte superada.", "a", "2026")
            .expect("ato selado");
        // Selo gravado antes da leitura selada continua conferindo.
        assert_eq!(act.hash, canonical_hash(&act.body()).unwrap());
        assert!(source(vec![(act.clone(), act.hash.clone())]).is_ok());

        let column = "0".repeat(64);
        assert!(matches!(source(vec![(act.clone(), column)]), Err(CoreError::Integrity(_))));
        let mut changed = act.clone();
        changed.actor_id = "outro".into();
        assert!(matches!(source(vec![(changed, act.hash.clone())]), Err(CoreError::Integrity(_))));
    }

    #[test]
    fn completed_execution_without_valid_result_seal_is_refused() {
        let input = json!({});
        let snapshot = json!({});
        let mut completed = execution(&input, &snapshot);
        completed.status = ExecutionStatus::Completed;
        completed.result = Some(json!({"method": "regression"}));
        completed.result_hash = Some("0".repeat(64));
        assert!(matches!(RawExecution::new(completed).verify(), Err(CoreError::Integrity(_))));
    }
}
