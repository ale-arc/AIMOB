//! Professional framing judgment over a sealed factor IC80 (#59): the appraiser grades items 1 and
//! 3 of Table 3, and Table 4 gives the foundation grade the four items sustain.
//!
//! It is the same immutable act of the regression (`crate::framing`), without inference
//! diagnostics. The software refuses a grade the frozen case does not sustain and never assigns
//! one; the documentary plan and the sealed result stay as they were.
use crate::{
    CoreError, Result,
    domain::{Document, Subject, justification, resolve_professional_identity},
    framing::{self, FoundationTables, ItemJudgment, ReviewInput},
    models::{Decision, FramingReview, FrozenCalculation, LocalProfile},
    variables::lacks_analyzed_value,
};
use aimob_engine::{
    factors::foundation,
    linear::framing::{FoundationGrade, item_label, reference},
};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// Method declared by the sealed act, which tells it apart from a regression review.
pub const METHOD: &str = "factors";

/// Validates and builds the canonical, sealed JSON document for an immutable framing review of a
/// factor IC80 execution.
pub fn build_review_document(
    input: &ReviewInput,
    frozen: &FrozenCalculation,
    recorded_at: &str,
    local_profile: &LocalProfile,
) -> Result<(Value, String)> {
    justification(&input.justification)?;
    let professional = resolve_professional_identity(
        &input.professional_name,
        &input.professional_registration,
        &local_profile.evaluator_name,
        &local_profile.professional_registration,
        "Identifique profissional e registro declarado.",
    )?;
    if input.requirements_ref.is_some()
        || !input.diagnostic_reviews.is_empty()
        || input.transformed_estimand.is_some()
    {
        return Err(CoreError::invalid(
            "Diagnósticos, requisitos de inferência e estimando transformado são da regressão; a avaliação de fatores não os registra.",
        ));
    }
    let document = &frozen.document;
    let subject = document
        .subjects
        .iter()
        .find(|subject| subject.id == input.subject_id)
        .ok_or_else(|| CoreError::invalid("Avaliando ausente da execução."))?;
    let evidence = frozen
        .recognized
        .factor_document_evidence(&input.subject_id.to_string())
        .map_err(|error| CoreError::invalid(error.to_string()))?;
    let foundation::Basis { profile, mut items, precision } =
        foundation::basis(&evidence).map_err(|error| CoreError::invalid(error.to_string()))?;
    if profile["profileHash"].as_str() != Some(&input.profile_hash) {
        return Err(CoreError::conflict("O perfil mudou; confira novamente o julgamento."));
    }

    let tables = FoundationTables::factors(&profile);
    let used = used_characteristics(document);
    framing::apply_item_judgments(input, document, &profile, &tables, &mut items, |judgment| {
        validate_item(judgment, document, subject, &used)
    })?;
    let mut derived = foundation::assess(&profile, &items);
    framing::require_sustained_grade(input.final_grade, &derived, &tables)?;
    framing::require_item_justifications(input.final_grade, &items)?;
    framing::validate_precision(input, document, &precision["state"], &profile, tables.items)?;
    framing::validate_additional_requirements(input, document, &profile, &tables)?;
    if input.final_grade == Some(FoundationGrade::Three) {
        require_sample_addresses(document)?;
    }

    derived["final_grade"] = json!(input.final_grade);
    derived["is_final"] = json!(true);
    derived["precision"] = precision;
    derived["pending_additional_requirements"] = Value::Null;
    let body = json!({
        "method": METHOD,
        "framing": derived,
        "profile": reference(&profile),
        "meanIntervalContract": evidence.mean_interval_contract,
        "familyRef": evidence.family_ref,
        "usedCharacteristics": used,
    });
    framing::seal_review(
        framing::with_input(body, input)?,
        input,
        document,
        professional,
        frozen.execution.revision,
        recorded_at,
    )
}

/// Characteristics of the factors applied to the active elements of the frozen case.
fn used_characteristics(document: &Document) -> BTreeSet<&String> {
    let active: BTreeSet<_> =
        document.sample.iter().filter(|e| !e.excluded).map(|e| e.id.as_str()).collect();
    document
        .factor_preparation
        .iter()
        .flat_map(|configuration| &configuration.assignments)
        .filter(|assignment| active.contains(assignment.element_id.as_str()))
        .flat_map(|assignment| &assignment.factors)
        .map(|factor| &factor.characteristic_key)
        .collect()
}

/// The first used characteristic the record does not declare. A text characteristic counts too:
/// here it is not mere identification, a factor was applied on it.
fn missing_characteristic<'a>(
    document: &Document,
    used: &BTreeSet<&'a String>,
    values: &BTreeMap<String, f64>,
    texts: &BTreeMap<String, String>,
) -> Option<&'a String> {
    used.iter().copied().find(|key| {
        let is_text = |v: &crate::domain::Variable| v.key == **key && v.representation == "text";
        if document.variables.iter().any(is_text) {
            texts.get(*key).is_none_or(|text| text.trim().is_empty())
        } else {
            lacks_analyzed_value(document, [*key], values, texts)
        }
    })
}

/// Requirement 9.2.2.1 of the final Grade III: the address of every market datum. The source is
/// already asked for at any grade of item 3.
fn require_sample_addresses(document: &Document) -> Result<()> {
    let without_address = document.sample.iter().find(|element| {
        !element.excluded
            && element.address.as_deref().is_none_or(|address| address.trim().is_empty())
    });
    match without_address {
        Some(element) => Err(CoreError::invalid(format!(
            "Grau III exige o endereço completo dos dados de mercado (9.2.2.1): registre na amostra o do elemento {}.",
            element.id
        ))),
        None => Ok(()),
    }
}

fn validate_characterization(
    grade: FoundationGrade,
    document: &Document,
    subject: &Subject,
    used: &BTreeSet<&String>,
) -> Result<()> {
    let keys: Vec<_> = used.iter().copied().collect();
    framing::validate_characterization_item(Some(grade), document, subject, &keys)?;
    if grade > FoundationGrade::One
        && let Some(key) =
            missing_characteristic(document, used, &subject.values, &subject.text_values)
    {
        return Err(CoreError::invalid(format!(
            "Item 1 Grau II/III exige a característica {key}, usada como fator, declarada no avaliando {}.",
            subject.designation
        )));
    }
    Ok(())
}

/// What the frozen case must hold for the grade the appraiser proposes (Table 3, items 1 and 3).
fn validate_item(
    judgment: &ItemJudgment,
    document: &Document,
    subject: &Subject,
    used: &BTreeSet<&String>,
) -> Result<()> {
    if judgment.grade.is_none() {
        return Ok(());
    }
    match judgment.item_id.as_str() {
        "1" => {
            let paradigm = subject.dossier.as_ref().is_some_and(|d| d.paradigm.is_some());
            if judgment.grade == Some(FoundationGrade::One) && !paradigm {
                return validate_characterization(FoundationGrade::Two, document, subject, used)
                    .map_err(|_| {
                        CoreError::invalid(
                            "Item 1 Grau I é a adoção de situação paradigma. Sem ela declarada, o imóvel real precisa de dossiê com descrição física e das características usadas como fator.",
                        )
                    });
            }
            judgment
                .grade
                .map_or(Ok(()), |grade| validate_characterization(grade, document, subject, used))
        }
        "3" => {
            framing::validate_market_data_item(judgment, document)?;
            for element in document.sample.iter().filter(|element| !element.excluded) {
                if let Some(key) =
                    missing_characteristic(document, used, &element.values, &element.text_values)
                {
                    return Err(CoreError::invalid(format!(
                        "Item 3 exige a característica {key}, usada como fator, identificada no elemento {}.",
                        element.id
                    )));
                }
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

/// Why the foundation of the memory is not concluded; `None` when the judgment that counts has a
/// final grade. `bound` are the judgments of this exact result and subject, newest first. Once a
/// decision exists, only the judgment sealed in it counts: that is what the report carries.
pub(crate) fn pending_reason(
    decision: Option<&Decision>,
    bound: &[FramingReview],
) -> Option<String> {
    let review = match decision {
        Some(decision) => &decision.document["framingReview"]["document"],
        None => bound.first().map_or(&Value::Null, |review| &review.document),
    };
    if !review.is_object() {
        return Some(if decision.is_some() && !bound.is_empty() {
            "A decisão selada não traz a avaliação profissional dos itens 1 e 3; registre a decisão com o julgamento vinculado.".into()
        } else {
            format!(
                "Itens 1 ({}) e 3 ({}) sem avaliação profissional registrada para este cálculo.",
                item_label("characterization"),
                item_label("market_data_identification")
            )
        });
    }
    let judged = &review["framing"];
    if judged["final_grade"].is_string() {
        return None;
    }
    let unmet: Vec<_> = judged["items"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|item| item["candidate_grade"].is_null())
        .map(framing::item_name)
        .collect();
    Some(if unmet.is_empty() {
        "A avaliação profissional foi registrada sem grau final de fundamentação.".into()
    } else {
        format!("Fundamentação sem grau: não atendido o {}.", unmet.join(" e o "))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The preparation refuses a missing numeric characteristic, but a source without input field
    /// lets a text one through; the judgment is where it is asked for.
    #[test]
    fn a_text_characteristic_used_as_factor_is_asked_on_subject_and_elements() {
        let fixture: Value =
            serde_json::from_str(include_str!("../tests/fixtures/factor-fa-public.json")).unwrap();
        let mut document: Document = serde_json::from_value(fixture["document"].clone()).unwrap();
        document.subjects[0].dossier = Some(
            serde_json::from_value(json!({
                "characterization": {"address": "Rua DEMO, 10", "registration": "",
                    "documentaryDescription": "", "physicalDescription": "Descrição DEMO.",
                    "occupation": ""},
                "assumptions": "", "limitations": ""
            }))
            .unwrap(),
        );
        let typology = "typology".to_string();
        let used = BTreeSet::from([&typology]);
        let judged = |document: &Document, id: &str, grade: &str| {
            let judgment: ItemJudgment = serde_json::from_value(json!({"itemId": id,
                "grade": grade, "justification": "", "references": [], "evidenceIds": []}))
            .unwrap();
            validate_item(&judgment, document, &document.subjects[0], &used)
                .map_err(|error| error.to_string())
        };
        assert_eq!(judged(&document, "1", "II"), Ok(()));
        assert_eq!(judged(&document, "3", "I"), Ok(()));
        document.subjects[0].text_values.remove(&typology);
        document.sample[1].text_values.insert(typology.clone(), " ".into());
        assert!(judged(&document, "1", "II").unwrap_err().contains("typology"));
        assert!(judged(&document, "3", "I").unwrap_err().contains("FA-B"));

        // Grade I is the paradigm situation; without one, the real property has to be characterized.
        assert!(judged(&document, "1", "I").unwrap_err().contains("situação paradigma"));
        document.subjects[0].dossier.as_mut().unwrap().paradigm = Some(
            serde_json::from_value(json!({"kind": "virtual", "justification": "Hipótese DEMO."}))
                .unwrap(),
        );
        assert_eq!(judged(&document, "1", "I"), Ok(()));
        assert!(judged(&document, "1", "II").unwrap_err().contains("paradigma declarada"));
    }
}
