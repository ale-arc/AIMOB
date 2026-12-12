//! O que as frentes de renda e de custo declaram e só o núcleo pode conferir: a data-base e as
//! evidências citadas são as do próprio caso. A regra é uma só; cada frente dá o nome com que a
//! recusa aponta a declaração.

use crate::{CoreError, Result, domain::Document};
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
        evidence_ids: impl IntoIterator<Item = &'a String>,
    ) -> Result<()> {
        if base_date != document.base_date {
            return Err(CoreError::invalid(match self {
                Self::Income => "A data-base das premissas de renda deve ser a data-base do caso.",
                Self::Cost => "A data-base da composição do custo deve ser a data-base do caso.",
            }));
        }
        self.check_evidence(document, evidence_ids)
    }

    /// Confere só as evidências, para a declaração que não leva data-base própria.
    pub(crate) fn check_evidence<'a>(
        self,
        document: &Document,
        evidence_ids: impl IntoIterator<Item = &'a String>,
    ) -> Result<()> {
        let evidence: BTreeSet<String> =
            document.evidence.iter().map(|item| item.id.to_string()).collect();
        if evidence_ids.into_iter().any(|id| !evidence.contains(id)) {
            return Err(CoreError::invalid(match self {
                Self::Income => {
                    "A fonte de uma premissa de renda cita evidência que não está neste caso."
                }
                Self::Cost => "Uma declaração do custo cita evidência que não está neste caso.",
            }));
        }
        Ok(())
    }
}
