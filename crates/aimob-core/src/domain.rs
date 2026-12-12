use crate::{CoreError, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use uuid::Uuid;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Variable {
    pub key: String,
    pub label: String,
    pub unit: String,
    #[serde(default = "representation")]
    pub representation: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scale: Option<crate::dossier::QualitativeScale>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub distribution: Option<String>,
    /// Display precision only; recorded values are never rounded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decimals: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expected_sign: Option<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub sign_justification: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub derivation: Option<crate::variables::Derivation>,
}

fn representation() -> String {
    "quantitative".into()
}

/// Set of dichotomous variables describing a single characteristic (NBR 14653-2, A.8).
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Grouping {
    pub key: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference: Option<String>,
    pub members: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Subject {
    pub id: Uuid,
    pub designation: String,
    pub values: BTreeMap<String, f64>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub text_values: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dossier: Option<crate::dossier::SubjectDossier>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Comparable {
    pub id: String,
    pub values: BTreeMap<String, f64>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub text_values: BTreeMap<String, String>,
    #[serde(default)]
    pub excluded: bool,
    #[serde(default)]
    pub justification: String,
    #[serde(default)]
    pub source: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub collected_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data_nature: Option<String>,
    /// Local identification of the market datum; never enters the calculation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub address: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub observed_locally: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub photo_evidence_ids: Vec<Uuid>,
    /// Critério e execução de origem de uma exclusão assistida (saneamento guiado).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sanitation: Option<SanitationOrigin>,
}

/// Proveniência de uma exclusão assistida: a execução, o hash da amostra que ela examinou
/// e o critério que motivou o exame. A decisão continua sendo do profissional.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SanitationOrigin {
    pub execution_id: Uuid,
    pub sample_hash: String,
    pub criterion: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub statistic: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub threshold: Option<f64>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Document {
    pub title: String,
    pub purpose: String,
    pub objective: String,
    pub base_date: String,
    pub dependent: Variable,
    pub variables: Vec<Variable>,
    pub subjects: Vec<Subject>,
    pub sample: Vec<Comparable>,
    pub independent_variables: Vec<String>,
    #[serde(default)]
    pub transformations: BTreeMap<String, String>,
    #[serde(default = "identity")]
    pub dependent_transformation: String,
    #[serde(default = "confidence")]
    pub confidence_level: f64,
    /// Professional justification of the chosen method and procedure (NBR 14653-2, 10.1 g).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub method_justification: String,
    /// Historical factor command (legacy JSON); new treatments use `factor_preparation`.
    #[serde(default)]
    pub factors: Option<Value>,
    /// Canonical factor configuration over the audited sample (F1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub factor_preparation: Option<crate::factor_preparation::Configuration>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub requester: Option<crate::dossier::Requester>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub market_diagnosis: Option<crate::dossier::Statement>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shared_assumptions: Option<crate::dossier::Statement>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shared_limitations: Option<crate::dossier::Statement>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub evidence: Vec<crate::dossier::EvidenceReference>,
    /// `total` or `unit`, declared by the appraiser; never inferred.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dependent_category: Option<String>,
    /// Quantitative variable chosen by the appraiser to convert between unit and total values.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_variable: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub groupings: Vec<Grouping>,
    /// Professional record of the interaction check required by NBR 14653-2, 8.2.1.4.1 f.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub interaction_verification: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub model_coherence: Vec<crate::model_behavior::CoherenceVerdict>,
    /// Professional notes on the multivariate support of each subject (#676).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub support_notes: Vec<crate::support::SupportNote>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inference_scope: Option<aimob_engine::linear::inference_scope::Configuration>,
    /// Estimator of Y on the original scale declared by the appraiser; absent means the
    /// simple inverse. The lognormal mean requires Y in log/log10 and justified assumptions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retransformation: Option<aimob_engine::linear::retransformation::Configuration>,
    /// Model search declared by the appraiser; absent means the historical defaults.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_search: Option<crate::model_search::Configuration>,
    /// Candidate of a sealed model search applied to this revision's model, with its criterion.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub search_selection: Option<crate::search_selection::Selection>,
    /// Provenance of each confirmed sample import: file, sheet, column mapping and units.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sample_imports: Vec<crate::sample_import::SampleImportRecord>,
    /// Premissas monetárias e cronograma de renda (R1); ausente nos casos sem renda.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub income_schedule: Option<aimob_engine::financial::income::schedule::Schedule>,
    /// Premissas da capitalização direta da renda estabilizada (R2); ausente nos casos sem ela.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub income_capitalization:
        Option<aimob_engine::financial::income::capitalization::Capitalization>,
    /// Encerramento do fluxo de caixa descontado sobre o cronograma de renda (R3); ausente nos
    /// casos sem DCF.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub income_dcf: Option<aimob_engine::financial::income::dcf::Dcf>,
    /// Aproveitamento hipotético e aquisição linear do método involutivo (R4); ausente nos casos
    /// sem involutivo.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub involutive: Option<aimob_engine::financial::income::involutive::Involutive>,
    /// Cenários adverso e favorável, sensibilidades e escolha sobre a família de renda declarada
    /// (R5); ausente nos casos sem cenários.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub income_scenarios: Option<aimob_engine::financial::income::scenarios::Scenarios>,
    /// Fontes, áreas e composição do custo de reprodução das benfeitorias (C1); ausente nos
    /// casos sem custo.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_composition: Option<aimob_engine::financial::cost::Composition>,
    /// Depreciação das benfeitorias e base de reedição sobre a composição do custo (C2); ausente
    /// nos casos sem depreciação.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_depreciation: Option<aimob_engine::financial::cost::depreciation::Depreciation>,
    /// Terreno, fator de comercialização e cenários do método evolutivo (C3); ausente nos casos
    /// sem ele.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_evolutive: Option<aimob_engine::financial::cost::evolutive::Evolutive>,
}

fn identity() -> String {
    "identity".into()
}

fn confidence() -> f64 {
    0.8
}

/// Validates that a professional justification has 10 to 4000 non-whitespace characters.
pub fn justification(value: &str) -> Result<()> {
    if !(10..=4000).contains(&value.chars().filter(|c| !c.is_whitespace()).count()) {
        return Err(CoreError::invalid("A justificativa deve conter entre 10 e 4000 caracteres."));
    }
    Ok(())
}

/// Resolves professional name and registration from explicit inputs, falling back to `local_profile`.
pub fn resolve_professional_identity(
    name: &str,
    registration: &str,
    fallback_name: &str,
    fallback_registration: &str,
    missing_message: &str,
) -> Result<(String, String)> {
    fn resolve_part<'a>(input: &'a str, fallback: &'a str) -> &'a str {
        let trimmed = input.trim();
        if trimmed.is_empty() { fallback.trim() } else { trimmed }
    }
    let resolved_name = resolve_part(name, fallback_name);
    let resolved_registration = resolve_part(registration, fallback_registration);
    if resolved_name.is_empty()
        || resolved_registration.is_empty()
        || resolved_name.chars().count() > 200
        || resolved_registration.chars().count() > 200
    {
        return Err(CoreError::invalid(missing_message));
    }
    Ok((resolved_name.to_string(), resolved_registration.to_string()))
}

impl Document {
    /// Hash da amostra ativa, idêntico ao que o motor publica nas sugestões de saneamento.
    pub fn active_sample_hash(&self) -> String {
        let active: Vec<_> = self.sample.iter().filter(|record| !record.excluded).collect();
        let ids: Vec<String> = active.iter().map(|record| record.id.clone()).collect();
        let rows: Vec<BTreeMap<String, f64>> =
            active.iter().map(|record| record.values.clone()).collect();
        aimob_engine::linear::sanitation::sample_hash(&ids, &rows)
    }

    /// Validates all domain invariants of an appraisal document before persistence or execution.
    pub fn validate(&self) -> Result<()> {
        crate::dossier::validate(self)?;
        crate::model_behavior::validate(self)?;
        crate::support::validate(self)?;
        if let Some(retransformation) = &self.retransformation {
            retransformation
                .validate(&self.dependent_transformation)
                .map_err(CoreError::invalid)?;
        }
        if let Some(scope) = &self.inference_scope {
            crate::inference::validate(scope)?;
        }
        crate::sample_import::validate_records(&self.sample_imports)?;
        crate::model_search::validate(self)?;
        crate::search_selection::validate(self)?;
        if !(2..=200).contains(&self.title.trim().chars().count())
            || self.purpose.trim().is_empty()
            || self.objective.trim().is_empty()
        {
            return Err(CoreError::invalid("Informe título, finalidade e objetivo."));
        }
        if !self.method_justification.trim().is_empty() {
            justification(&self.method_justification)?;
        }
        crate::calendar::CivilDate::parse(&self.base_date)
            .ok_or_else(|| CoreError::invalid("Data-base inválida."))?;
        crate::income_schedule::validate(self)?;
        crate::income_capitalization::validate(self)?;
        crate::income_dcf::validate(self)?;
        crate::involutive::validate(self)?;
        crate::income_scenarios::validate(self)?;
        crate::cost_composition::validate(self)?;
        crate::cost_depreciation::validate(self)?;
        crate::cost_evolutive::validate(self)?;
        if self.variables.len() > 250 || self.subjects.len() > 100 || self.sample.len() > 20000 {
            return Err(CoreError::invalid(
                "Documento excede os limites de variáveis, avaliandos ou amostra.",
            ));
        }
        if !self.confidence_level.is_finite()
            || self.confidence_level < 0.5
            || self.confidence_level >= 1.0
        {
            return Err(CoreError::invalid("Confiança deve estar entre 0,5 e 1."));
        }
        let mut keys = BTreeSet::new();
        for variable in std::iter::once(&self.dependent).chain(&self.variables) {
            if variable.key.is_empty()
                || variable.key.len() > 64
                || !variable.key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                || variable.label.trim().is_empty()
                || !keys.insert(variable.key.clone())
            {
                return Err(CoreError::invalid("Definições de variável inválidas ou repetidas."));
            }
            if !crate::variables::REPRESENTATIONS.contains(&variable.representation.as_str()) {
                return Err(CoreError::invalid("Representação de variável inválida."));
            }
        }
        crate::variables::validate(self)?;
        let mut subject_ids = BTreeSet::new();
        for subject in &self.subjects {
            if !subject_ids.insert(subject.id) || subject.designation.trim().is_empty() {
                return Err(CoreError::invalid(
                    "Avaliandos devem possuir identidade e designação únicas.",
                ));
            }
            self.validate_values(&subject.values, false)?;
        }
        let mut ids = BTreeSet::new();
        for comparable in &self.sample {
            if let Some(date) = &comparable.collected_at {
                crate::dossier::date(date)?;
            }
            if comparable.data_nature.as_deref().is_some_and(|nature| {
                !["offer", "transaction", "assessment", "other"].contains(&nature)
            }) {
                return Err(CoreError::invalid("Natureza do dado inválida."));
            }
            if comparable.id.trim().is_empty() || !ids.insert(&comparable.id) {
                return Err(CoreError::invalid(
                    "Elementos de mercado devem possuir identificadores únicos.",
                ));
            }
            if comparable.excluded {
                justification(&comparable.justification)?;
            }
            self.validate_identification(comparable)?;
            if let Some(origin) = &comparable.sanitation {
                let criterion = origin.criterion.trim().chars().count();
                if !comparable.excluded
                    || !(1..=200).contains(&criterion)
                    || origin.sample_hash.len() != 64
                    || origin.statistic.into_iter().chain(origin.threshold).any(|v| !v.is_finite())
                {
                    return Err(CoreError::invalid(
                        "Origem de saneamento inválida ou em elemento não excluído.",
                    ));
                }
            }
            self.validate_values(&comparable.values, true)?;
        }
        let mut selected = BTreeSet::new();
        for key in &self.independent_variables {
            if !self.variables.iter().any(|v| &v.key == key) || !selected.insert(key) {
                return Err(CoreError::invalid("Regressoras selecionadas inválidas ou repetidas."));
            }
        }
        Ok(())
    }

    /// Local identification links only image evidence of this revision to the element.
    fn validate_identification(&self, comparable: &Comparable) -> Result<()> {
        if comparable.address.as_deref().is_some_and(|a| a.chars().count() > 1000) {
            return Err(CoreError::invalid(format!(
                "Endereço do elemento {} excede 1000 caracteres.",
                comparable.id
            )));
        }
        let unique: BTreeSet<_> = comparable.photo_evidence_ids.iter().collect();
        if comparable.photo_evidence_ids.len() > 30
            || unique.len() != comparable.photo_evidence_ids.len()
            || comparable.photo_evidence_ids.iter().any(|id| !self.is_photo(*id))
        {
            return Err(CoreError::invalid(format!(
                "Fotografias do elemento {} devem ser imagens únicas (até 30) anexadas a esta revisão.",
                comparable.id
            )));
        }
        Ok(())
    }

    /// Whether `id` is a PNG/JPEG evidence attached to this revision.
    pub fn is_photo(&self, id: Uuid) -> bool {
        self.evidence.iter().any(|e| {
            e.id == id && ["image/png", "image/jpeg"].contains(&e.artifact.media_type.as_str())
        })
    }

    fn validate_values(
        &self,
        values: &BTreeMap<String, f64>,
        include_dependent: bool,
    ) -> Result<()> {
        for (key, value) in values {
            if !value.is_finite() {
                return Err(CoreError::invalid("Valores devem ser finitos."));
            }
            let variable = self
                .variables
                .iter()
                .chain(include_dependent.then_some(&self.dependent))
                .find(|v| &v.key == key)
                .ok_or_else(|| CoreError::invalid(format!("Variável não declarada: {key}")))?;
            if variable.representation == "text" {
                return Err(CoreError::invalid(format!(
                    "{} é variável de texto: o valor vai no campo de texto, não no numérico.",
                    variable.label
                )));
            }
            if variable.derivation.is_some() {
                return Err(CoreError::invalid(format!(
                    "{} é derivada pelo sistema e não aceita valor digitado.",
                    variable.label
                )));
            }
            if variable.representation == "dichotomous" && ![0.0, 1.0].contains(value) {
                return Err(CoreError::invalid("Variável dicotômica exige 0 ou 1."));
            }
            if variable.representation == "allocated_code" && (*value < 1.0 || value.fract() != 0.0)
            {
                return Err(CoreError::invalid(format!(
                    "Código alocado exige número natural positivo (1, 2, 3…) em {}. \
                     Recodifique a partir de 1 (0, 1, 2 → 1, 2, 3) ou declare a variável \
                     como quantitativa, se for uma contagem.",
                    variable.label
                )));
            }
        }
        Ok(())
    }
}
