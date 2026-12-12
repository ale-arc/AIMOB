//! Foundation of the factor treatment by Tables 3 and 4 (#59).
//!
//! Items 2 and 4 come from the sealed IC80 evidence, through the documentary plan. Items 1 and 3
//! start without grade: the engine never infers them, and the professional act
//! (`aimob-core`, `factor_framing`) records the grade on the item before the tables are applied.
use super::{documentary_framing, mean_interval::DocumentEvidence};
use crate::{EngineError, linear::framing};
use serde_json::{Value, json};

/// What a professional judgment of the factor foundation is recorded over.
pub struct Basis {
    /// The full profile the documentary protocol names.
    pub profile: Value,
    /// The four items of Table 3: 2 and 4 graded, 1 and 3 waiting for the appraiser.
    pub items: Vec<Value>,
    /// Precision by the original IC80, as the sealed evidence published it.
    pub precision: Value,
}

/// Name of an additional requirement of grade III (9.2.2.1) in the reports.
pub fn requirement_label(key: &str) -> &str {
    match key {
        "full_report_modality" => "Modalidade completa do laudo",
        "complete_address_and_source_identification" => {
            "Identificação completa dos endereços e das fontes dos dados de mercado"
        }
        "adopted_value_equals_central_tendency_point_estimate" => {
            "Adoção da estimativa de tendência central"
        }
        other => other,
    }
}

/// Reads the items of Table 3 and the precision from the sealed evidence, without recalculating.
pub fn basis(evidence: &DocumentEvidence<'_>) -> Result<Basis, EngineError> {
    let (profile, _) = documentary_framing::profile()?;
    let plan = documentary_framing::project(evidence, json!({}))?;
    let table = &profile["rules"]["factorTreatment"]["foundation"]["table3"];
    let missing = || EngineError::Domain("Perfil ou plano sem itens da Tabela 3.".into());
    let rules = table["items"].as_array().ok_or_else(missing)?;
    let planned = plan["table3"]["items"].as_array().ok_or_else(missing)?;
    let items = rules
        .iter()
        .map(|rule| {
            let item = planned.iter().find(|item| item["id"] == rule["id"]).ok_or_else(missing)?;
            let mut output = rule.clone();
            let grade = &item["candidateGrade"];
            output["candidate_grade"] = grade.clone();
            output["points"] = item["points"].as_u64().map_or(json!(0), |points| json!(points));
            output["reference_id"] = table["referenceId"].clone();
            output["status"] = json!(if rule["evaluation"] == "professional" {
                "professional"
            } else if grade.is_string() {
                "met"
            } else {
                "unavailable_or_not_met"
            });
            output["observed"] = item["facts"]["count"].clone();
            Ok(output)
        })
        .collect::<Result<Vec<_>, EngineError>>()?;
    let precision = precision(evidence.mean_interval, &profile["rules"]["precision"]);
    Ok(Basis { profile, items, precision })
}

/// Applies Table 4 to the items of Table 3. An item without grade, professional or not, leaves
/// the foundation without grade.
pub fn assess(profile: &Value, items: &[Value]) -> Value {
    let tables = &profile["rules"]["factorTreatment"]["foundation"];
    framing::foundation_by_tables(&tables["table3"], &tables["table4"], items)
}

fn precision(interval: &Value, rule: &Value) -> Value {
    let published = &interval["precision"];
    let grade = published["qualifiedGrade"].as_str().filter(|grade| *grade != "not_enquadrado");
    let state = match (grade, published["state"] == "qualified") {
        (Some(_), _) => "classified",
        (None, true) => "not_classifiable",
        (None, false) => "not_qualified",
    };
    json!({
        "grade": grade, "state": state, "reason": published["reason"],
        "reference_id": rule["referenceId"], "confidence_level": rule["confidenceLevel"],
        "relative_width": interval["originalRelativeWidthPercent"]["value"],
    })
}
