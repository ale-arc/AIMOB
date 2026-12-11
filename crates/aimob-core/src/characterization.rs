//! Caracterização do avaliando por roteiro e origem dos valores usados nas variáveis.
//!
//! NBR 14653-2:2011, 7.2, 7.3.1 a 7.3.4 e 8.1.2; NBR 14653-1 corrigida/2019, 6.3.4 e 6.3.5.

use crate::{CoreError, Result, domain::Document, dossier::text};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Seção fixa do roteiro de caracterização.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum GuideSection {
    Region,
    Land,
    Improvements,
    Legislation,
    UndocumentedImprovements,
    ValueAffectingStudies,
    EfficientUse,
}

impl GuideSection {
    pub const ALL: [Self; 7] = [
        Self::Region,
        Self::Land,
        Self::Improvements,
        Self::Legislation,
        Self::UndocumentedImprovements,
        Self::ValueAffectingStudies,
        Self::EfficientUse,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Region => "região",
            Self::Land => "terreno",
            Self::Improvements => "edificações e benfeitorias",
            Self::Legislation => "legislação e restrições",
            Self::UndocumentedImprovements => "benfeitorias não documentadas",
            Self::ValueAffectingStudies => "estudos ou projetos que afetem o valor",
            Self::EfficientUse => "aproveitamento eficiente",
        }
    }
}

/// Conteúdo de uma seção: texto ou "não se aplica" com motivo.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GuideEntry {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub not_applicable_reason: Option<String>,
}

impl GuideEntry {
    /// A seção conta como preenchida com texto ou com motivo de não aplicação.
    pub fn is_filled(&self) -> bool {
        !self.text.trim().is_empty()
            || self.not_applicable_reason.as_deref().is_some_and(|r| !r.trim().is_empty())
    }
}

/// Origem do valor do avaliando usado numa variável.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ValueOrigin {
    Inspection,
    Document,
    Requester,
    ParadigmHypothesis,
}

impl ValueOrigin {
    pub fn label(self) -> &'static str {
        match self {
            Self::Inspection => "observado na vistoria",
            Self::Document => "documento",
            Self::Requester => "informado pelo contratante",
            Self::ParadigmHypothesis => "hipótese do paradigma",
        }
    }
}

/// Validates guide sections and value origins of one subject characterization.
pub fn validate(
    sections: &BTreeMap<GuideSection, GuideEntry>,
    value_origins: &BTreeMap<String, ValueOrigin>,
    has_paradigm: bool,
    document: &Document,
) -> Result<()> {
    for (section, entry) in sections {
        text(&entry.text)?;
        if let Some(reason) = &entry.not_applicable_reason {
            text(reason)?;
            if !entry.text.trim().is_empty() {
                return Err(CoreError::invalid(format!(
                    "Seção {} do roteiro: informe o texto ou marque \"não se aplica\", não ambos.",
                    section.label()
                )));
            }
        }
    }
    for (key, origin) in value_origins {
        if !document.variables.iter().any(|v| &v.key == key) {
            return Err(CoreError::invalid("Origem de valor cita variável inexistente."));
        }
        if *origin == ValueOrigin::ParadigmHypothesis && !has_paradigm {
            return Err(CoreError::invalid(
                "Origem \"hipótese do paradigma\" exige situação paradigma declarada.",
            ));
        }
    }
    Ok(())
}

/// Lists the guide sections still lacking text or a not-applicable reason.
pub fn pending(sections: &BTreeMap<GuideSection, GuideEntry>) -> Vec<String> {
    GuideSection::ALL
        .into_iter()
        .filter(|section| !sections.get(section).is_some_and(GuideEntry::is_filled))
        .map(|section| format!("Caracterização incompleta: {}", section.label()))
        .collect()
}
