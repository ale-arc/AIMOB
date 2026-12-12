//! Leitura selada dos atos profissionais: o enquadramento e a decisão de adoção (#855).
//!
//! O corpo selado de cada ato é o seu documento inteiro: a montagem do ato o sela com
//! [`seal`](super::seal) e a leitura daqui o confere com o mesmo `seal`. O vínculo do ato à
//! execução, ao cálculo congelado e ao avaliando fica com o dono do vínculo (`crate::framing`,
//! `crate::decisions`), que recebe o ato já conferido.

use super::{confer, listed_record};
use crate::{
    Result,
    models::{Decision, FramingReview, SealedListItem},
};

/// Registro bruto de um enquadramento profissional, como o repositório do dono o leu.
#[derive(Debug)]
pub struct RawFramingReview(FramingReview);

impl RawFramingReview {
    /// Embala o registro lido pelo adapter; o adapter não confere nada.
    pub fn new(review: FramingReview) -> Self {
        Self(review)
    }

    /// Leitura selada do **enquadramento**: confere o documento contra o selo gravado.
    pub fn verify(self) -> Result<FramingReview> {
        let divergent = "Integridade de enquadramento profissional divergente do selo registrado.";
        confer(&self.0.document, Some(&self.0.hash), divergent)?;
        Ok(self.0)
    }

    /// Leitura selada do enquadramento **como item de lista**: a divergência do selo vira incidente com a
    /// identidade e o motivo, sem o conteúdo lido; os demais erros sobem.
    pub fn verify_listed(self) -> Result<SealedListItem<FramingReview>> {
        listed_record(self.0.id, self.verify())
    }
}

/// Registro bruto de uma decisão de adoção, como o repositório do dono o leu.
#[derive(Debug)]
pub struct RawDecision(Decision);

impl RawDecision {
    /// Embala o registro lido pelo adapter; o adapter não confere nada.
    pub fn new(decision: Decision) -> Self {
        Self(decision)
    }

    /// Leitura selada da **decisão**: confere o documento contra o selo gravado.
    pub fn verify(self) -> Result<Decision> {
        let divergent = "Integridade de decisão profissional divergente do selo registrado.";
        confer(&self.0.document, Some(&self.0.hash), divergent)?;
        Ok(self.0)
    }

    /// Leitura selada da decisão **como item de lista**: a divergência do selo vira incidente com a
    /// identidade e o motivo, sem o conteúdo lido; os demais erros sobem.
    pub fn verify_listed(self) -> Result<SealedListItem<Decision>> {
        listed_record(self.0.id, self.verify())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CoreError, sealed_read::seal};
    use serde_json::{Value, json};
    use uuid::Uuid;

    fn decision(document: Value, hash: String) -> Decision {
        Decision {
            id: Uuid::nil(),
            appraisal_id: Uuid::nil(),
            execution_id: Uuid::nil(),
            subject_id: Uuid::nil(),
            hash,
            document,
            created_at: "2026-12-11T00:00:00Z".into(),
        }
    }

    #[test]
    fn the_write_seal_is_the_one_the_read_confers() {
        let document = json!({"value": "5000.00", "subject": {"id": "s"}});
        let hash = seal(&document).unwrap();
        assert!(RawDecision::new(decision(document, hash)).verify().is_ok());
    }

    #[test]
    fn a_changed_document_with_the_seal_intact_is_refused() {
        let hash = seal(&json!({"value": "5000.00"})).unwrap();
        let tampered = decision(json!({"value": "9000.00"}), hash);
        assert!(matches!(RawDecision::new(tampered).verify(), Err(CoreError::Integrity(_))));
    }
}
