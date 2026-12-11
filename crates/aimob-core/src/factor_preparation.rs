//! Canonical factor preparation (F1): the audited sample of the case, the explicit reference and
//! one assignment per element, compiled against frozen source versions. No price is retyped and
//! no element catalogue exists outside the sample; nothing is homogenized or adopted here.

use crate::{CoreError, Result, domain::Document};
use aimob_engine::{
    canonical::canonical_hash,
    factors::source_contract::{
        Assignment, CanonicalElement, ContextKeys, Factor, FrozenReference, InputField,
        Preparation, PriceBasis, ReferenceKind, Request, SourceDocument, SourceVersion,
        ValueCategory, canonical_sample_projection, contract, date,
    },
    methods::{Command, Method},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use uuid::Uuid;

/// Reference of the homogenization, chosen explicitly by the appraiser.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Reference {
    pub kind: ReferenceKind,
    pub justification: String,
}

/// Factor configuration stored in the case: the subject chosen in the case, the reference and
/// the assignments by sample element. Prices and attributes are read from the sample itself.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Configuration {
    pub subject_id: Uuid,
    pub reference: Reference,
    pub context_keys: ContextKeys,
    #[serde(default)]
    pub assignments: Vec<Assignment>,
}

/// Paradigm situation (#727) is read from the subject's declaration, never inferred; the real
/// property and the paradigm keep distinct identities.
fn frozen_reference(document: &Document, configuration: &Configuration) -> Result<FrozenReference> {
    let subject = document
        .subjects
        .iter()
        .find(|subject| subject.id == configuration.subject_id)
        .ok_or_else(|| {
        CoreError::invalid("A referência deve identificar um avaliando deste caso.")
    })?;
    crate::domain::justification(&configuration.reference.justification)?;
    let paradigm = subject.dossier.as_ref().and_then(|dossier| dossier.paradigm.as_ref());
    let (id, designation) = match (&configuration.reference.kind, paradigm) {
        (ReferenceKind::AppraisedProperty, None) => {
            (subject.id.to_string(), subject.designation.clone())
        }
        (ReferenceKind::ParadigmSituation, Some(paradigm)) => (
            format!("{}:paradigm", subject.id),
            format!("Situação paradigma {} de {}", paradigm.kind.label(), subject.designation),
        ),
        (ReferenceKind::AppraisedProperty, Some(_)) => {
            return Err(CoreError::invalid(
                "O avaliando tem situação paradigma declarada: a referência é o paradigma, não o imóvel real.",
            ));
        }
        (ReferenceKind::ParadigmSituation, None) => {
            return Err(CoreError::invalid(
                "Declare a situação paradigma do avaliando antes de usá-la como referência; a ausência de cadastro não seleciona paradigma.",
            ));
        }
    };
    Ok(FrozenReference {
        kind: configuration.reference.kind.clone(),
        id,
        designation,
        values: subject.values.clone(),
        texts: subject.text_values.clone(),
        justification: configuration.reference.justification.clone(),
    })
}

/// Declared price category and base: unit or total prices with an explicit base attribute.
fn price_basis(document: &Document, reference: &FrozenReference) -> Result<PriceBasis> {
    let base_key = document
        .base_variable
        .as_deref()
        .ok_or_else(|| CoreError::invalid("Declare a categoria e a base dos preços observados."))?;
    let base = document
        .variables
        .iter()
        .find(|variable| variable.key == base_key && variable.representation == "quantitative")
        .ok_or_else(|| CoreError::invalid("A base exige atributo quantitativo declarado."))?;
    let currency_unit = document.dependent.unit.split('/').next().unwrap_or_default().trim();
    let identity = (base_key.to_string(), currency_unit.to_string(), base.unit.clone());
    let category = match document.dependent_category.as_deref() {
        Some("unit") => ValueCategory::Unit {
            base_key: identity.0,
            currency_unit: identity.1,
            base_unit: identity.2,
        },
        Some("total") => ValueCategory::Total {
            base_key: identity.0,
            currency_unit: identity.1,
            base_unit: identity.2,
        },
        _ => {
            return Err(CoreError::invalid(
                "Declare preços totais ou unitários com base explícita.",
            ));
        }
    };
    let reference_base = reference
        .values
        .get(base_key)
        .copied()
        .filter(|value| value.is_finite() && *value > 0.0)
        .ok_or_else(|| CoreError::invalid("Declare a base positiva da referência escolhida."))?;
    Ok(PriceBasis {
        dependent_key: document.dependent.key.clone(),
        label: document.dependent.label.clone(),
        unit: document.dependent.unit.clone(),
        category,
        base_label: base.label.clone(),
        reference_base,
        source: "Base declarada no dicionário e nos dados do caso; comprovação documental específica não estabelecida por esta preparação.".into(),
    })
}

/// Compiles the preparation command over the resolved source versions.
pub fn prepare(document: &Document, source_versions: &[SourceVersion]) -> Result<Command> {
    decode(serde_json::to_value(request(document, source_versions, false)?)?)
}

/// F2 may examine a declared zero coefficient; the preparation admission stays as it was.
pub fn prepare_for_homogenization(
    document: &Document,
    source_versions: &[SourceVersion],
) -> Result<Value> {
    Ok(serde_json::to_value(request(document, source_versions, true)?)?)
}

pub(crate) fn decode(wire: Value) -> Result<Command> {
    Command::decode(Method::Factors, wire).map_err(|error| CoreError::invalid(error.to_string()))
}

fn request(
    document: &Document,
    source_versions: &[SourceVersion],
    allow_zero: bool,
) -> Result<Request> {
    document.validate()?;
    let configuration = document.factor_preparation.as_ref().ok_or_else(|| {
        CoreError::invalid("Configure as fontes e os ajustes do tratamento por fatores.")
    })?;
    let reference = frozen_reference(document, configuration)?;
    let price_basis = price_basis(document, &reference)?;
    let base_key = document.base_variable.clone().unwrap_or_default();
    let mut assignments = BTreeMap::new();
    for assignment in &configuration.assignments {
        if !document.sample.iter().any(|element| element.id == assignment.element_id)
            || assignments.insert(assignment.element_id.as_str(), assignment).is_some()
        {
            return Err(CoreError::invalid(
                "Ajustes exigem elemento único e existente na amostra auditada.",
            ));
        }
    }
    let reference_date =
        date(&document.base_date).map_err(|e| CoreError::invalid(e.to_string()))?;
    for element in document.sample.iter().filter(|element| !element.excluded) {
        if !matches!(element.data_nature.as_deref(), Some("offer" | "transaction")) {
            return Err(CoreError::invalid(
                "Declare oferta ou transação em cada comparável ativo, sem natureza presumida.",
            ));
        }
        let assignment = assignments.get(element.id.as_str()).ok_or_else(|| {
            CoreError::invalid("Declare o fator oferta e os ajustes de cada comparável ativo.")
        })?;
        crate::domain::justification(&assignment.offer.justification)?;
        if !assignment.offer.value.is_finite() || assignment.offer.value <= 0.0 {
            return Err(CoreError::invalid(
                "Fator oferta deve ser positivo e finito, com motivo também para o valor neutro.",
            ));
        }
        if element
            .values
            .get(&document.dependent.key)
            .is_none_or(|value| !value.is_finite() || *value <= 0.0)
            || element.values.get(&base_key).is_none_or(|value| !value.is_finite() || *value <= 0.0)
        {
            return Err(CoreError::invalid(
                "Preço observado e base exigem valores positivos próprios do comparável ativo.",
            ));
        }
        let collected = element.collected_at.as_deref().ok_or_else(|| {
            CoreError::invalid("Declare a data de coleta de cada comparável ativo.")
        })?;
        if date(collected).map_err(|e| CoreError::invalid(e.to_string()))? > reference_date {
            return Err(CoreError::invalid(
                "Coleta posterior à data-base não sustenta esta preparação.",
            ));
        }
        if element.source.trim().is_empty() {
            return Err(CoreError::invalid("Declare a origem de cada comparável ativo."));
        }
        for factor in &assignment.factors {
            validate_application(
                document,
                &reference,
                element,
                &configuration.context_keys,
                factor,
                source_versions,
                allow_zero,
            )?;
        }
    }
    let elements: Vec<CanonicalElement> = document
        .sample
        .iter()
        .map(|element| CanonicalElement {
            id: element.id.clone(),
            observed_value: element.values.get(&document.dependent.key).copied(),
            values: element.values.clone(),
            texts: element.text_values.clone(),
            data_nature: element.data_nature.clone(),
            collected_at: element.collected_at.clone(),
            source: element.source.clone(),
            excluded: element.excluded,
            justification: element.justification.clone(),
            base_value: element.values.get(&base_key).copied(),
            assignment: assignments.get(element.id.as_str()).map(|a| (*a).clone()),
        })
        .collect();
    let canonical_sample_hash = canonical_hash(&canonical_sample_projection(&elements))
        .map_err(|error| CoreError::invalid(error.to_string()))?;
    Ok(Request {
        sources_contract: contract(),
        preparation: Preparation {
            subject_id: configuration.subject_id.to_string(),
            reference_date: document.base_date.clone(),
            reference,
            context_keys: configuration.context_keys.clone(),
            price_basis,
            canonical_sample_hash,
            elements,
            source_versions: source_versions.to_vec(),
        },
    })
}

fn validate_application(
    document: &Document,
    reference: &FrozenReference,
    element: &crate::domain::Comparable,
    context_keys: &ContextKeys,
    factor: &Factor,
    sources: &[SourceVersion],
    allow_zero: bool,
) -> Result<()> {
    let source = sources
        .iter()
        .find(|source| {
            source.source_id == factor.source_ref.source_id
                && source.version == factor.source_ref.version
                && source.hash == factor.source_ref.hash
        })
        .ok_or_else(|| {
            CoreError::invalid("A fonte deve identificar versão e hash resolvidos pelo caso.")
        })?;
    validate_context(document, reference, element, context_keys, &source.document)?;
    validate_period(document, element, &source.document)?;
    let field = source
        .document
        .application_field
        .characteristics
        .iter()
        .find(|field| field.key == factor.characteristic_key)
        .ok_or_else(|| {
            CoreError::invalid("A característica não pertence ao campo declarado da fonte.")
        })?;
    if !factor.value.is_finite()
        || factor.value < 0.0
        || (!allow_zero && factor.value == 0.0)
        || factor.value < field.minimum
        || factor.value > field.maximum
    {
        return Err(CoreError::invalid(
            "Fator fora do campo declarado; justificativa não amplia a fonte.",
        ));
    }
    match &field.input_field {
        Some(InputField::Numeric { unit, minimum, maximum }) => {
            if !document.variables.iter().any(|definition| {
                definition.key == factor.characteristic_key
                    && definition.unit == *unit
                    && definition.representation != "text"
            }) {
                return Err(CoreError::invalid(
                    "A unidade do atributo não corresponde ao campo da fonte.",
                ));
            }
            for values in [&reference.values, &element.values] {
                if values
                    .get(&factor.characteristic_key)
                    .is_none_or(|value| !value.is_finite() || value < minimum || value > maximum)
                {
                    return Err(CoreError::invalid(
                        "Atributo da referência ou do comparável fora do domínio da fonte.",
                    ));
                }
            }
        }
        Some(InputField::Text { values }) => {
            for texts in [&reference.texts, &element.text_values] {
                if texts.get(&factor.characteristic_key).is_none_or(|value| !values.contains(value))
                {
                    return Err(CoreError::invalid(
                        "Atributo textual fora do domínio declarado da fonte.",
                    ));
                }
            }
        }
        None => {} // The frozen source keeps its documentary pending; nothing is calculated.
    }
    Ok(())
}

fn validate_context(
    document: &Document,
    reference: &FrozenReference,
    element: &crate::domain::Comparable,
    keys: &ContextKeys,
    source: &SourceDocument,
) -> Result<()> {
    if keys.region_key == keys.typology_key {
        return Err(CoreError::invalid("Região e tipologia exigem atributos textuais distintos."));
    }
    for (key, supported) in [
        (&keys.region_key, &source.application_field.regions),
        (&keys.typology_key, &source.application_field.typologies),
    ] {
        if !document
            .variables
            .iter()
            .any(|definition| definition.key == *key && definition.representation == "text")
        {
            return Err(CoreError::invalid(
                "Contexto da fonte exige variável textual declarada no dicionário.",
            ));
        }
        for texts in [&reference.texts, &element.text_values] {
            if texts
                .get(key)
                .is_none_or(|value| value.trim().is_empty() || !supported.contains(value))
            {
                return Err(CoreError::invalid(
                    "Região ou tipologia da referência ou do comparável não sustentada pela fonte.",
                ));
            }
        }
    }
    Ok(())
}

fn validate_period(
    document: &Document,
    element: &crate::domain::Comparable,
    source: &SourceDocument,
) -> Result<()> {
    let parse = |value: &str| date(value).map_err(|error| CoreError::invalid(error.to_string()));
    let reviewed = parse(&source.reviewed_at)?;
    let reference_date = parse(&document.base_date)?;
    let ascertained = parse(&source.ascertained_at)?;
    if ascertained > reviewed || ascertained > reference_date {
        return Err(CoreError::invalid(
            "Apuração futura ou posterior à revisão não sustenta o período declarado da fonte.",
        ));
    }
    let from = parse(&source.application_field.valid_from)?;
    let until = parse(&source.application_field.valid_until)?;
    let collected = parse(element.collected_at.as_deref().unwrap_or_default())?;
    if from > until
        || [collected, reference_date].iter().any(|value| *value < from || *value > until)
    {
        return Err(CoreError::invalid(
            "Período da fonte não cobre a coleta e a data-base deste caso.",
        ));
    }
    let protocol: serde_json::Value =
        serde_json::from_str(include_str!("../../../protocols/urban-factor-sources/1.0.0.json"))
            .expect("bundled factor source protocol");
    let maximum_years = protocol["rules"]["reviewMaximumCivilYears"]
        .as_u64()
        .and_then(|years| i32::try_from(years).ok())
        .expect("bundled civil review limit");
    let year = reviewed.0 + maximum_years;
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let day = if reviewed.1 == 2 && reviewed.2 == 29 && !leap { 28 } else { reviewed.2 };
    if reviewed > reference_date || reference_date > (year, reviewed.1, day) {
        return Err(CoreError::invalid(
            "Revisão futura ou fora do prazo civil declarado no protocolo da fonte.",
        ));
    }
    Ok(())
}
