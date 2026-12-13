//! O que as frentes de renda e de custo declaram e só o núcleo pode conferir: a data-base e as
//! evidências citadas são as do próprio caso. A regra é uma só; cada frente dá o nome com que a
//! recusa aponta a declaração, e o motor diz quem cita cada evidência.

use crate::{CoreError, Result, domain::Document};
use aimob_engine::financial::citation::Citation;
use std::collections::BTreeSet;

/// Frente financeira cuja declaração é conferida contra o caso.
#[derive(Clone, Copy)]
pub(crate) enum Front {
    Income,
    Cost,
}

impl Front {
    /// Confere a data-base declarada e as evidências citadas.
    pub(crate) fn bind_to_case<'a>(
        self,
        document: &Document,
        base_date: &str,
        citations: impl IntoIterator<Item = Citation<'a>>,
    ) -> Result<()> {
        if base_date != document.base_date {
            return Err(CoreError::invalid(match self {
                Self::Income => "A data-base das premissas de renda deve ser a data-base do caso.",
                Self::Cost => "A data-base da composição do custo deve ser a data-base do caso.",
            }));
        }
        self.check_evidence(document, citations)
    }

    /// Confere só as evidências, para a declaração que não leva data-base própria. A recusa
    /// aponta a primeira citação ausente, na ordem em que o motor as entrega.
    pub(crate) fn check_evidence<'a>(
        self,
        document: &Document,
        citations: impl IntoIterator<Item = Citation<'a>>,
    ) -> Result<()> {
        let evidence: BTreeSet<String> =
            document.evidence.iter().map(|item| item.id.to_string()).collect();
        let Some(Citation { by, evidence_id }) =
            citations.into_iter().find(|citation| !evidence.contains(citation.evidence_id))
        else {
            return Ok(());
        };
        let declaration = match self {
            Self::Income => format!("A fonte {by} das premissas de renda"),
            Self::Cost => format!("A declaração {by} do custo"),
        };
        Err(CoreError::invalid(format!(
            "{declaration} cita a evidência {evidence_id}, que não está neste caso."
        )))
    }
}
