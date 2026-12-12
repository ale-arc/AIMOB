//! Leitura selada dos fatos de fatores: recibos e atos dos juízos da amostra (F4) e a memória de
//! evidências (F5).
//!
//! O corpo selado de um recibo ou ato é o seu documento; o da memória, a sua montagem. A escrita
//! os sela com [`seal`](super::seal) e a leitura daqui os confere com o mesmo `seal`. O vínculo
//! do fato ao caso, à execução congelada e ao artefato DOCX fica com o dono do vínculo
//! (`crate::factor_sample_judgments`, `crate::factor_documents`), que recebe o fato já conferido.

use super::{confer, listed_record};
use crate::{
    CoreError, Result, factor_documents::FactorDocument, factor_sample_judgments::Fact,
    models::SealedListItem,
};
use uuid::Uuid;

/// Registro bruto de um recibo ou ato F4, como o repositório do dono o leu.
#[derive(Debug)]
pub struct RawFact(Fact);

impl RawFact {
    /// Embala o registro lido pelo adapter; o adapter não confere nada.
    pub fn new(fact: Fact) -> Self {
        Self(fact)
    }

    /// Leitura selada do **recibo ou ato**: confere o documento contra o selo gravado.
    pub fn verify(self) -> Result<Fact> {
        confer(
            &self.0.document,
            Some(&self.0.hash),
            "Ato de fatores divergente do selo registrado.",
        )?;
        Ok(self.0)
    }
}

/// Registro bruto de uma memória de evidências F5, como o repositório do dono o leu.
#[derive(Debug)]
pub struct RawFactorDocument {
    id: Uuid,
    /// Ausente quando o artefato gravado não se lê.
    document: Option<FactorDocument>,
}

impl RawFactorDocument {
    /// Embala o registro lido pelo adapter; o adapter não confere nada.
    pub fn new(document: FactorDocument) -> Self {
        Self { id: document.id, document: Some(document) }
    }

    /// Registro cujo artefato gravado não se lê: sobra só a identidade, e a leitura o recusa.
    pub fn without_artifact(id: Uuid) -> Self {
        Self { id, document: None }
    }

    /// Leitura selada da **memória**: confere a montagem contra o selo gravado.
    pub fn verify(self) -> Result<FactorDocument> {
        let document = self.document.ok_or_else(|| {
            CoreError::integrity("Artefato registrado da memória de fatores ilegível.")
        })?;
        let divergent = "Montagem da memória de fatores diverge do selo registrado.";
        confer(&document.assembly, Some(&document.assembly_hash), divergent)?;
        Ok(document)
    }

    /// Leitura selada da memória **como item de lista**. `bind` confere o vínculo dela à execução
    /// congelada e ao artefato: a divergência de qualquer um vira incidente desta memória; os
    /// demais erros sobem.
    pub fn verify_listed(
        self,
        bind: impl FnOnce(FactorDocument) -> Result<FactorDocument>,
    ) -> Result<SealedListItem<FactorDocument>> {
        listed_record(self.id, self.verify().and_then(bind))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sealed_read::seal;
    use serde_json::json;

    fn fact(document: serde_json::Value, hash: String) -> Fact {
        Fact { id: Uuid::nil(), hash, document }
    }

    #[test]
    fn the_write_seal_is_the_one_the_read_confers() {
        let document = json!({"elementId": "E-1", "action": "exclude"});
        let hash = seal(&document).unwrap();
        assert!(RawFact::new(fact(document, hash)).verify().is_ok());
    }

    #[test]
    fn a_changed_document_with_the_seal_intact_is_refused() {
        let hash = seal(&json!({"elementId": "E-1", "action": "exclude"})).unwrap();
        let tampered = fact(json!({"elementId": "E-1", "action": "retain"}), hash);
        assert!(matches!(RawFact::new(tampered).verify(), Err(CoreError::Integrity(_))));
    }
}
