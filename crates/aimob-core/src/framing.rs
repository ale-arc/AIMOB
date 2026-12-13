//! Professional framing judgment over a frozen execution. The regression act is built here; the
//! factor act (`crate::factor_framing`) reuses the same input, statements and item guards over its
//! own tables. Calculations stay in `aimob-engine`.

use crate::{
    CoreError, Result,
    characterization::ValueOrigin,
    domain::{Document, justification, resolve_professional_identity},
    models::{FramingReview, LocalProfile},
    review_regime::{self, Answer, EvidenceRef, RequirementsRef},
    variables::lacks_analyzed_value,
};
use aimob_engine::linear::framing::{self, FoundationGrade};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use uuid::Uuid;

const DIAGNOSTICS: &[(&str, &str)] = &[
    ("normality", "Normalidade"),
    ("homoscedasticity", "Homocedasticidade"),
    ("influence", "Influência"),
    ("autocorrelation", "Autocorrelação"),
    ("multicollinearity", "Multicolinearidade"),
    ("outliers", "Valores atípicos"),
    ("robust_comparison", "Comparação clássica e robusta"),
];

fn diagnostic_label(key: &str) -> Option<&'static str> {
    DIAGNOSTICS.iter().find(|(k, _)| *k == key).map(|(_, label)| *label)
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Statement {
    pub justification: String,
    pub references: Vec<String>,
    pub evidence_ids: Vec<Uuid>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ItemJudgment {
    pub item_id: String,
    pub grade: Option<FoundationGrade>,
    #[serde(flatten)]
    pub statement: Statement,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DiagnosticReview {
    pub key: String,
    pub procedure: String,
    pub conclusion: String,
    /// Frozen evidence this review answers; derived from the sealed result when omitted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evidence_ref: Option<EvidenceRef>,
    #[serde(flatten)]
    pub statement: Statement,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdditionalRequirement {
    pub key: String,
    #[serde(flatten)]
    pub statement: Statement,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TransformedEstimand {
    pub estimand: String,
    pub limitations: String,
}

/// Input payload to record an immutable professional framing judgment for a regression execution or
/// a factor IC80 execution.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReviewInput {
    /// Frozen review requirements the appraiser examined (current regime only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub requirements_ref: Option<RequirementsRef>,
    pub execution_id: Uuid,
    pub subject_id: Uuid,
    pub result_hash: String,
    pub snapshot_hash: String,
    pub profile_hash: String,
    #[serde(default)]
    pub professional_name: String,
    #[serde(default)]
    pub professional_registration: String,
    pub final_grade: Option<FoundationGrade>,
    pub justification: String,
    pub item_judgments: Vec<ItemJudgment>,
    pub diagnostic_reviews: Vec<DiagnosticReview>,
    pub additional_requirements: Vec<AdditionalRequirement>,
    pub precision_justification: Option<Statement>,
    pub transformed_estimand: Option<TransformedEstimand>,
    /// Sealed review of the same subject explicitly copied as the starting draft.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_review_id: Option<Uuid>,
}

/// The pair of foundation tables a method is framed by, read from the profile of the execution.
pub(crate) struct FoundationTables<'a> {
    /// Items table and its name in messages.
    pub items: &'a Value,
    pub items_name: &'static str,
    /// Framing table and the name of the pair in messages.
    pub framing: &'a Value,
    pub pair_name: &'static str,
}

impl<'a> FoundationTables<'a> {
    fn regression(profile: &'a Value) -> Self {
        let rules = &profile["rules"]["foundation"];
        Self {
            items: &rules["table1"],
            items_name: "Tabela 1",
            framing: &rules["table2"],
            pair_name: "Tabelas 1/2",
        }
    }
    pub(crate) fn factors(profile: &'a Value) -> Self {
        let rules = &profile["rules"]["factorTreatment"]["foundation"];
        Self {
            items: &rules["table3"],
            items_name: "Tabela 3",
            framing: &rules["table4"],
            pair_name: "Tabelas 3/4",
        }
    }
    /// Clause of the additional requirements of the final Grade III, as messages cite it.
    fn grade_iii_clause(&self) -> &'a str {
        let clause = self.framing["grades"]["III"]["additionalRequirements"]["referenceId"]
            .as_str()
            .unwrap_or_default();
        clause.strip_prefix("NBR2-").unwrap_or(clause)
    }
}

/// Whether the sealed act judged a factor execution; regression acts carry no method.
pub(crate) fn is_factor_review(review: &FramingReview) -> bool {
    review.document["method"] == crate::factor_framing::METHOD
}

/// Accepts a copy origin only when it is a review of the same appraisal, method and subject;
/// `source` comes from the sealed read.
pub fn validate_source_review(
    input: &ReviewInput,
    appraisal_id: Uuid,
    factors: bool,
    source: Option<&FramingReview>,
) -> Result<()> {
    let Some(source_id) = input.source_review_id else {
        return Ok(());
    };
    let source = source
        .filter(|s| s.id == source_id && s.appraisal_id == appraisal_id)
        .ok_or_else(|| CoreError::invalid("Conferência de origem inexistente nesta avaliação."))?;
    if source.subject_id != input.subject_id {
        return Err(CoreError::invalid("A conferência de origem pertence a outro avaliando."));
    }
    if is_factor_review(source) != factors {
        return Err(CoreError::invalid("A conferência de origem é de outro método."));
    }
    Ok(())
}

pub(crate) fn item_name(item: &Value) -> String {
    format!(
        "item {} ({})",
        item["id"].as_str().unwrap_or("?"),
        framing::item_label(item["key"].as_str().unwrap_or_default())
    )
}

fn validate_statement(
    statement: &Statement,
    document: &Document,
    subject_id: Uuid,
    profile: &Value,
    items_table: &Value,
) -> Result<()> {
    justification(&statement.justification)?;
    if statement.references.is_empty()
        || statement.references.len() > 30
        || statement.evidence_ids.len() > 100
    {
        return Err(CoreError::invalid("Julgamento exige referências exatas e limitadas."));
    }
    let refs =
        profile["references"].as_array().ok_or_else(|| CoreError::invalid("Perfil sem fontes."))?;
    for reference in &statement.references {
        let (base, suffix) = reference
            .split_once(':')
            .map(|(base, suffix)| (base, Some(suffix)))
            .unwrap_or((reference, None));
        let valid_suffix = suffix.is_none_or(|suffix| {
            items_table["referenceId"].as_str() == Some(base)
                && suffix.strip_prefix("item").is_some_and(|id| {
                    items_table["items"]
                        .as_array()
                        .is_some_and(|items| items.iter().any(|i| i["id"].as_str() == Some(id)))
                })
        });
        if !valid_suffix || !refs.iter().any(|r| r["id"].as_str() == Some(base)) {
            return Err(CoreError::invalid("Referência não pertence ao perfil da execução."));
        }
    }
    let unique: BTreeSet<_> = statement.evidence_ids.iter().collect();
    if unique.len() != statement.evidence_ids.len()
        || statement.evidence_ids.iter().any(|id| {
            !document.evidence.iter().any(|e| e.id == *id && e.subject_ids.contains(&subject_id))
        })
    {
        return Err(CoreError::invalid("Evidência não pertence à revisão e ao avaliando."));
    }
    Ok(())
}

/// Records each judgment on its item. `sustained` refuses a grade the frozen record of the method
/// does not sustain; it never assigns one.
pub(crate) fn apply_item_judgments(
    input: &ReviewInput,
    document: &Document,
    profile: &Value,
    tables: &FoundationTables<'_>,
    items: &mut [Value],
    sustained: impl Fn(&ItemJudgment) -> Result<()>,
) -> Result<()> {
    let mut seen = BTreeSet::new();
    for judgment in &input.item_judgments {
        if !seen.insert(judgment.item_id.as_str()) {
            return Err(CoreError::invalid(format!(
                "Item {} da {} duplicado na conferência.",
                judgment.item_id, tables.items_name
            )));
        }
        let item = items
            .iter_mut()
            .find(|i| i["id"].as_str() == Some(&judgment.item_id))
            .ok_or_else(|| {
                CoreError::invalid(format!(
                    "Item {} inexistente na {} do perfil.",
                    judgment.item_id, tables.items_name
                ))
            })?;
        validate_statement(&judgment.statement, document, input.subject_id, profile, tables.items)?;
        if item["evaluation"] == "professional" {
            if judgment.grade.is_some_and(|g| !item["criteria"][g.as_str()].is_string()) {
                return Err(CoreError::invalid("Grau não definido pelo perfil."));
            }
            sustained(judgment)?;
            item["candidate_grade"] = json!(judgment.grade);
            item["status"] = json!("professional_recorded");
            item["points"] = judgment
                .grade
                .as_ref()
                .map_or(json!(0), |g| tables.items["pointsByGrade"][g.as_str()].clone());
        } else if judgment.grade.is_some() {
            return Err(CoreError::invalid(format!(
                "O {} é automático: registre a justificativa sem atribuir grau.",
                item_name(item)
            )));
        }
        item["professional_evidence"] = serde_json::to_value(judgment)?;
    }
    if let Some(missing) = items.iter().find(|i| {
        i["evaluation"] == "professional" && !seen.contains(i["id"].as_str().unwrap_or(""))
    }) {
        return Err(CoreError::invalid(format!("Confira o {}.", item_name(missing))));
    }
    Ok(())
}

/// NBR 14653-2 9.1.2 and product policy: every item not met, or below the final grade, is justified.
pub(crate) fn require_item_justifications(
    final_grade: Option<FoundationGrade>,
    items: &[Value],
) -> Result<()> {
    for item in items {
        let grade = item["candidate_grade"].as_str().and_then(FoundationGrade::from_code);
        let below = match (grade, final_grade) {
            (None, _) => true,
            (Some(grade), Some(final_grade)) => grade < final_grade,
            (Some(_), None) => false,
        };
        if below && !item["professional_evidence"].is_object() {
            let reason = if grade.is_none() { "não atendido" } else { "abaixo do grau final" };
            return Err(CoreError::invalid(format!(
                "Justifique o {}: item {reason}.",
                item_name(item)
            )));
        }
    }
    Ok(())
}

fn validate_item_requirements(
    judgment: &ItemJudgment,
    document: &Document,
    subject: &crate::domain::Subject,
) -> Result<()> {
    match judgment.item_id.as_str() {
        "1" => {
            let used: Vec<_> = document.independent_variables.iter().collect();
            let at_grade =
                |grade| validate_characterization_item(Some(grade), document, subject, &used);
            match judgment.grade {
                Some(FoundationGrade::One) => validate_paradigm_or_real_property(
                    subject,
                    || at_grade(FoundationGrade::Two),
                    "das variáveis do modelo",
                ),
                Some(grade) => at_grade(grade),
                None => Ok(()),
            }
        }
        "3" => validate_market_data_item(judgment, document),
        _ => Ok(()),
    }
}

/// Item 3 (identificação dos dados de mercado) read from the active elements of the revision.
pub(crate) fn validate_market_data_item(
    judgment: &ItemJudgment,
    document: &Document,
) -> Result<()> {
    let active: Vec<_> = document.sample.iter().filter(|s| !s.excluded).collect();
    if judgment.grade.is_some() && active.iter().any(|s| s.source.trim().is_empty()) {
        return Err(CoreError::invalid("Identifique a fonte de todos os elementos utilizados."));
    }
    if judgment.grade.is_some_and(|grade| grade >= FoundationGrade::Two)
        && active.iter().any(|s| {
            let keys = document.variables.iter().map(|v| &v.key);
            lacks_analyzed_value(document, keys, &s.values, &s.text_values)
        })
    {
        return Err(CoreError::invalid(
            "Item 3 Grau II/III exige todas as variáveis analisadas identificadas nos dados de mercado.",
        ));
    }
    if judgment.grade == Some(FoundationGrade::Three) {
        validate_grade_iii_market_evidence(document, &active, judgment)?;
    }
    Ok(())
}

/// Item 1 (caracterização do avaliando): the software records evidence and refuses what the
/// declaration cannot sustain; it never assigns the grade. `used` are the variables the method
/// used: the regressors of the model or the characteristics of the applied factors.
pub(crate) fn validate_characterization_item(
    grade: Option<FoundationGrade>,
    document: &Document,
    subject: &crate::domain::Subject,
    used: &[&String],
) -> Result<()> {
    if grade.is_some() && subject.dossier.is_none() {
        return Err(CoreError::invalid(
            "Enquadramento de caracterização exige dossiê do avaliando.",
        ));
    }
    if !grade.is_some_and(|grade| grade >= FoundationGrade::Two) {
        return Ok(());
    }
    let dossier =
        subject.dossier.as_ref().ok_or_else(|| CoreError::invalid("Caracterização ausente."))?;
    if dossier.paradigm.is_some() {
        return Err(CoreError::invalid(
            "Situação paradigma declarada: o item 1 não alcança Grau II ou III, porque a caracterização se refere à situação hipotética e não ao imóvel real.",
        ));
    }
    let keys: Vec<_> = if grade == Some(FoundationGrade::Three) {
        document.variables.iter().map(|v| &v.key).collect()
    } else {
        used.to_vec()
    };
    if dossier.characterization.physical_description.trim().is_empty()
        || lacks_analyzed_value(document, keys, &subject.values, &subject.text_values)
    {
        return Err(CoreError::invalid(
            "Caracterização incompleta para as variáveis do grau declarado.",
        ));
    }
    if grade == Some(FoundationGrade::Three) {
        for variable in &document.variables {
            match dossier.characterization.value_origins.get(&variable.key) {
                None => {
                    return Err(CoreError::invalid(format!(
                        "Item 1 Grau III exige origem registrada do valor do avaliando em {}.",
                        variable.label
                    )));
                }
                Some(ValueOrigin::ParadigmHypothesis) => {
                    return Err(CoreError::invalid(format!(
                        "Item 1 Grau III não aceita hipótese do paradigma como origem do valor em {}.",
                        variable.label
                    )));
                }
                Some(_) => {}
            }
        }
    }
    Ok(())
}

/// Item 1 Grade I is the adoption of a paradigm situation (Tables 1 and 3). Without one declared,
/// the real property has to sustain what Grade II asks of it, checked by `as_grade_two`;
/// `used_phrase` names, in the refusal, the variables the method used.
pub(crate) fn validate_paradigm_or_real_property(
    subject: &crate::domain::Subject,
    as_grade_two: impl FnOnce() -> Result<()>,
    used_phrase: &str,
) -> Result<()> {
    if subject.dossier.as_ref().is_some_and(|dossier| dossier.paradigm.is_some()) {
        return Ok(());
    }
    as_grade_two().map_err(|_| {
        CoreError::invalid(format!(
            "Item 1 Grau I é a adoção de situação paradigma. Sem ela declarada, o imóvel real precisa de dossiê com descrição física e {used_phrase}."
        ))
    })
}

/// The final Grade III asks for the address of every market datum (9.2.1.1 in regression, 9.2.2.1
/// in factors), whatever the grade of item 3; the source is already asked for at any grade of it.
pub(crate) fn require_sample_addresses(
    document: &Document,
    tables: &FoundationTables<'_>,
) -> Result<()> {
    let Some(element) = document.sample.iter().find(|element| {
        !element.excluded
            && element.address.as_deref().is_none_or(|address| address.trim().is_empty())
    }) else {
        return Ok(());
    };
    Err(CoreError::invalid(format!(
        "Grau III exige o endereço completo dos dados de mercado ({}): registre na amostra o do elemento {}.",
        tables.grade_iii_clause(),
        element.id
    )))
}

/// Item 3 Grade III reads the identification recorded on each active element of the revision.
fn validate_grade_iii_market_evidence(
    document: &Document,
    active: &[&crate::domain::Comparable],
    judgment: &ItemJudgment,
) -> Result<()> {
    if let Some(element) = active.iter().find(|e| {
        !e.observed_locally
            || e.address.as_deref().is_none_or(|a| a.trim().is_empty())
            || e.photo_evidence_ids.is_empty()
            || e.photo_evidence_ids.iter().any(|id| !document.is_photo(*id))
    }) {
        return Err(CoreError::invalid(format!(
            "Item 3 Grau III: registre na amostra endereço, observação local declarada e fotografias do elemento {}.",
            element.id
        )));
    }
    if judgment.statement.evidence_ids.is_empty() {
        return Err(CoreError::invalid(
            "Item 3 Grau III exige fotografias e observações locais referenciadas.",
        ));
    }
    Ok(())
}

fn validate_diagnostic_reviews(
    input: &ReviewInput,
    document: &Document,
    result_wire: &Value,
    profile: &Value,
) -> Result<()> {
    let current = review_regime::applies(result_wire);
    let mut diagnostics = BTreeSet::new();
    for review in &input.diagnostic_reviews {
        if review.conclusion.trim().is_empty() {
            return Err(CoreError::invalid(format!(
                "Escolha a conclusão do diagnóstico {}.",
                diagnostic_label(&review.key).unwrap_or(&review.key)
            )));
        }
        if diagnostic_label(&review.key).is_none()
            || !diagnostics.insert(&review.key)
            || !["graphical", "manual", "statistical"].contains(&review.procedure.as_str())
            || !["accepted", "accepted_with_limitations", "rejected", "not_applicable"]
                .contains(&review.conclusion.as_str())
        {
            return Err(CoreError::invalid(
                "Procedimento ou conclusão do diagnóstico inválido ou duplicado.",
            ));
        }
        let items_table = &profile["rules"]["foundation"]["table1"];
        validate_statement(&review.statement, document, input.subject_id, profile, items_table)?;
        if review.conclusion == "not_applicable" && review.procedure != "manual" {
            return Err(CoreError::invalid(
                "Não aplicabilidade exige decisão manual fundamentada, sem declarar teste executado.",
            ));
        }
        // Under the review regime the frozen evidence decides which procedure it admits.
        if !current
            && review.procedure == "statistical"
            && (review.key == "robust_comparison"
                || result_wire["diagnostics"][&review.key]["execution_status"] != "completed")
        {
            return Err(CoreError::invalid(
                "Diagnóstico não executado exige análise manual/gráfica explícita.",
            ));
        }
        if !current && review.conclusion == "rejected" {
            return Err(CoreError::invalid(
                "Pendência rejeitada exige corrigir a execução antes da decisão final.",
            ));
        }
    }
    if !current && diagnostics.len() != DIAGNOSTICS.len() {
        return Err(CoreError::invalid(
            "Registre a conferência de todos os diagnósticos e da inferência robusta.",
        ));
    }
    Ok(())
}

/// NBR 14653-2 9.2.3: a precision without grade is justified, and one above the last limit of
/// Table 5 also asks for the market diagnosis of the subject.
pub(crate) fn validate_precision(
    input: &ReviewInput,
    document: &Document,
    state: &Value,
    profile: &Value,
    items_table: &Value,
) -> Result<()> {
    if state != "classified" {
        let statement = input.precision_justification.as_ref().ok_or_else(|| {
            CoreError::invalid(
                "Precisão sem grau exige justificativa sobre a indisponibilidade ou diagnóstico de mercado.",
            )
        })?;
        validate_statement(statement, document, input.subject_id, profile, items_table)?;
        if state == "not_classifiable"
            && !document
                .market_diagnosis
                .as_ref()
                .is_some_and(|s| s.subject_ids.contains(&input.subject_id))
        {
            return Err(CoreError::invalid(
                "Nota da Tabela 5 exige diagnóstico de mercado deste avaliando.",
            ));
        }
    }
    Ok(())
}

fn validate_estimand(input: &ReviewInput, document: &Document) -> Result<()> {
    if document.dependent_transformation != "identity" {
        let estimand = input.transformed_estimand.as_ref().ok_or_else(|| {
            CoreError::invalid(
                "Explique o estimando e as limitações da inversão sob Y transformado.",
            )
        })?;
        justification(&estimand.estimand)?;
        justification(&estimand.limitations)?;
    }
    Ok(())
}

pub(crate) fn validate_additional_requirements(
    input: &ReviewInput,
    document: &Document,
    profile: &Value,
    tables: &FoundationTables<'_>,
) -> Result<()> {
    let mut additional = BTreeSet::new();
    for item in &input.additional_requirements {
        if !additional.insert(&item.key) {
            return Err(CoreError::invalid("Requisito adicional duplicado."));
        }
        validate_statement(&item.statement, document, input.subject_id, profile, tables.items)?;
    }
    if input.final_grade == Some(FoundationGrade::Three) {
        let rule = &tables.framing["grades"]["III"]["additionalRequirements"];
        let required = rule["items"].as_array().ok_or_else(|| {
            CoreError::invalid("Perfil não declara requisitos adicionais de Grau III.")
        })?;
        if required
            .iter()
            .any(|r| r.as_str().is_none_or(|r| !additional.iter().any(|key| key.as_str() == r)))
        {
            return Err(CoreError::invalid(format!(
                "Grau III exige cumprir e referenciar {} integralmente.",
                tables.grade_iii_clause()
            )));
        }
    }
    Ok(())
}

/// Reads the act under the current review regime; `None` for results sealed before it.
fn review_outcome(
    input: &ReviewInput,
    result_wire: &Value,
    profile: &Value,
) -> Result<Option<review_regime::Outcome>> {
    if !review_regime::applies(result_wire) {
        if input.requirements_ref.is_some()
            || input.diagnostic_reviews.iter().any(|review| review.evidence_ref.is_some())
        {
            return Err(CoreError::invalid(
                "Execução anterior ao regime de revisão por relevância; execute novamente.",
            ));
        }
        return Ok(None);
    }
    let answers: Vec<Answer<'_>> = input
        .diagnostic_reviews
        .iter()
        .map(|review| Answer {
            key: &review.key,
            procedure: &review.procedure,
            conclusion: &review.conclusion,
            evidence_ref: review.evidence_ref.as_ref(),
        })
        .collect();
    review_regime::assess(
        result_wire,
        profile,
        input.requirements_ref.as_ref(),
        &answers,
        input.final_grade.is_some(),
    )
    .map(Some)
}

/// Refuses a final grade above what the judged items sustain under the tables of the method.
pub(crate) fn require_sustained_grade(
    final_grade: Option<FoundationGrade>,
    derived: &Value,
    tables: &FoundationTables<'_>,
) -> Result<()> {
    if final_grade.is_some_and(|grade| {
        Some(grade) > derived["candidate_grade"].as_str().and_then(FoundationGrade::from_code)
    }) {
        return Err(CoreError::invalid(format!(
            "Grau final excede o enquadramento sustentado pelas {}.",
            tables.pair_name
        )));
    }
    Ok(())
}

/// Copies every field of the act into its sealed body, then who recorded it, when and over which
/// revision, and the sample the appraiser examined.
pub(crate) fn seal_review(
    mut body: Value,
    input: &ReviewInput,
    document: &Document,
    (professional_name, professional_registration): (String, String),
    revision: i32,
    recorded_at: &str,
) -> Result<(Value, String)> {
    let active: Vec<_> = document.sample.iter().filter(|s| !s.excluded).collect();
    body["activeElementIds"] = json!(active.iter().map(|s| &s.id).collect::<Vec<_>>());
    let item3_grade_iii = input
        .item_judgments
        .iter()
        .any(|j| j.item_id == "3" && j.grade == Some(FoundationGrade::Three));
    if item3_grade_iii {
        body["marketDataEvidence"] = json!(
            active
                .iter()
                .map(|s| json!({
                    "elementId": s.id,
                    "address": s.address,
                    "observedLocally": s.observed_locally,
                    "photoEvidenceIds": s.photo_evidence_ids,
                }))
                .collect::<Vec<_>>()
        );
    }
    body["professionalName"] = json!(professional_name);
    body["professionalRegistration"] = json!(professional_registration);
    body["actorId"] = json!("local");
    body["recordedAt"] = json!(recorded_at);
    body["revision"] = json!(revision);
    body["credentialStatus"] = json!("declared");

    let hash = crate::sealed_read::seal(&body)
        .map_err(|_| CoreError::invalid("Julgamento não canonicalizável."))?;
    Ok((body, hash))
}

/// The act as sent, field by field, over the evidence the builder derived.
pub(crate) fn with_input(mut body: Value, input: &ReviewInput) -> Result<Value> {
    for (key, value) in serde_json::to_value(input)?
        .as_object()
        .ok_or_else(|| CoreError::invalid("Julgamento inválido."))?
    {
        body[key] = value.clone();
    }
    Ok(body)
}

/// Validates and builds the canonical, sealed JSON document for an immutable framing review of a
/// regression execution.
pub fn build_review_document(
    input: &ReviewInput,
    document: &Document,
    result_wire: &Value,
    profile: &Value,
    revision: i32,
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
    if result_wire["compliance"]["profile"]["profileHash"].as_str() != Some(&input.profile_hash)
        || profile["profileHash"].as_str() != Some(&input.profile_hash)
    {
        return Err(CoreError::conflict("O perfil mudou; confira novamente o julgamento."));
    }
    let subject = document
        .subjects
        .iter()
        .find(|s| s.id == input.subject_id)
        .ok_or_else(|| CoreError::invalid("Avaliando ausente da execução."))?;
    let subject_id_str = input.subject_id.to_string();
    let projection = result_wire["projections"]
        .as_array()
        .and_then(|p| p.iter().find(|p| p["subject_property_id"].as_str() == Some(&subject_id_str)))
        .ok_or_else(|| CoreError::invalid("Sem evidência da projeção deste avaliando."))?;
    let framing_entry = result_wire["compliance"]["subjects"]
        .as_array()
        .and_then(|s| s.iter().find(|s| s["subject_property_id"].as_str() == Some(&subject_id_str)))
        .ok_or_else(|| {
            CoreError::invalid("Execução anterior ao dossiê de enquadramento; execute novamente.")
        })?;
    let mut items = framing_entry["items"]
        .as_array()
        .ok_or_else(|| CoreError::invalid("Sem itens de fundamentação."))?
        .clone();

    let tables = FoundationTables::regression(profile);
    apply_item_judgments(input, document, profile, &tables, &mut items, |judgment| {
        validate_item_requirements(judgment, document, subject)
    })?;

    if input.final_grade.is_some() && profile["classification"] != "official" {
        return Err(CoreError::invalid(
            "Perfil personalizado não registra grau normativo oficial; registre a análise sem grau.",
        ));
    }
    let mut derived = framing::foundation(profile, &items);
    // Results sealed before A.2 a was applied carry no evidence and are read as prior to it.
    let micronumerosity = &framing_entry["micronumerosity"];
    if micronumerosity["status"] == "not_met" {
        if input.final_grade.is_some() {
            return Err(CoreError::invalid(format!(
                "{} Registre a análise sem grau.",
                micronumerosity["reason"].as_str().unwrap_or("Micronumerosidade não atendida.")
            )));
        }
        derived["candidate_grade"] = Value::Null;
        derived["candidate_unavailable_reason"] = micronumerosity["reason"].clone();
    }
    if !micronumerosity.is_null() {
        derived["micronumerosity"] = micronumerosity.clone();
    }
    require_sustained_grade(input.final_grade, &derived, &tables)?;
    require_item_justifications(input.final_grade, &items)?;
    validate_diagnostic_reviews(input, document, result_wire, profile)?;
    let regime = review_outcome(input, result_wire, profile)?;
    let positive = regime.as_ref().is_none_or(review_regime::Outcome::positive);
    if positive {
        validate_precision(input, document, &projection["precision_state"], profile, tables.items)?;
        validate_estimand(input, document)?;
    }
    validate_additional_requirements(input, document, profile, &tables)?;
    if input.final_grade == Some(FoundationGrade::Three) {
        require_sample_addresses(document, &tables)?;
    }

    derived["final_grade"] = if positive { json!(input.final_grade) } else { Value::Null };
    derived["is_final"] = json!(positive);
    derived["precision"] = framing_entry["precision"].clone();
    derived["pending_additional_requirements"] = Value::Null;

    let body = json!({
        "framing": derived,
        "projection": projection,
        "profile": framing::reference(profile),
        "diagnosticEvidence": result_wire["diagnostics"],
        "robustComparison": result_wire["compliance"]["robust_comparison"],
    });
    let mut body = with_input(body, input)?;
    if let Some(regime) = &regime {
        // The sealed act names the frozen identities it answered, derived when omitted.
        if let Some(reviews) = body["diagnosticReviews"].as_array_mut() {
            for (review, evidence) in reviews.iter_mut().zip(&regime.evidence_refs) {
                review["evidenceRef"] = serde_json::to_value(evidence)?;
            }
        }
        let requirements = &regime.requirements;
        body["requirementsRef"] = json!({"contract": requirements["contract"],
            "requirementsHash": requirements["requirementsHash"]});
        body["reviewRequirements"] = requirements.clone();
        body["reviewOutcome"] = regime.to_json();
    }
    seal_review(body, input, document, professional, revision, recorded_at)
}

/// Verifies the exact execution/subject/profile binding of a framing review that already passed
/// the sealed read.
pub fn verify_review_binding(
    review: &FramingReview,
    appraisal_id: Uuid,
    execution_id: Uuid,
    subject_id: Uuid,
    result_hash: &str,
    snapshot_hash: &str,
    expected_profile_hash: Option<&str>,
) -> Result<()> {
    let review_profile_hash = review.document["profileHash"].as_str();
    let profile_matches = review_profile_hash.is_some()
        && review_profile_hash == review.document["profile"]["profileHash"].as_str()
        && expected_profile_hash.is_none_or(|expected| review_profile_hash == Some(expected));
    if review.appraisal_id != appraisal_id
        || review.execution_id != execution_id
        || review.subject_id != subject_id
        || review.document["executionId"] != json!(execution_id)
        || review.document["subjectId"] != json!(subject_id)
        || review.document["resultHash"].as_str() != Some(result_hash)
        || review.document["snapshotHash"].as_str() != Some(snapshot_hash)
        || !profile_matches
    {
        return Err(CoreError::invalid(
            "Enquadramento profissional não corresponde à execução e ao avaliando selecionados.",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: &str, key: &str, grade: Option<&str>, justified: bool) -> Value {
        let mut item = json!({"id": id, "key": key, "candidate_grade": grade});
        if justified {
            item["professional_evidence"] = json!({"justification": "Justificativa registrada."});
        }
        item
    }

    fn refusal(final_grade: Option<FoundationGrade>, items: &[Value]) -> Option<String> {
        match require_item_justifications(final_grade, items) {
            Err(CoreError::Invalid(message)) => Some(message),
            Err(other) => panic!("erro inesperado: {other:?}"),
            Ok(()) => None,
        }
    }

    fn document(dossier_patch: Value) -> Document {
        let mut dossier = json!({
            "characterization": {"address": "Rua A, 10", "registration": "Matrícula 1",
                "documentaryDescription": "Apartamento.", "physicalDescription": "Três quartos.",
                "occupation": "Ocupado"},
            "assumptions": "", "limitations": ""
        });
        for (key, value) in dossier_patch.as_object().into_iter().flatten() {
            dossier[key] = value.clone();
        }
        serde_json::from_value(json!({
            "title": "Caso", "purpose": "Valor de mercado", "objective": "Avaliação",
            "baseDate": "2026-11-21",
            "dependent": {"key": "unit_price", "label": "Valor unitário", "unit": "R$/m²"},
            "variables": [{"key": "area", "label": "Área privativa", "unit": "m²"}],
            "subjects": [{"id": "3f1e8f43-2a0c-4f0e-9d7e-5b1f7c1a2b3c", "designation": "Apto",
                "values": {"area": 80.0}, "dossier": dossier}],
            "sample": [], "independentVariables": ["area"]
        }))
        .expect("document")
    }

    fn check(grade: FoundationGrade, document: &Document) -> Result<()> {
        let used: Vec<_> = document.independent_variables.iter().collect();
        validate_characterization_item(Some(grade), document, &document.subjects[0], &used)
    }

    fn message(result: Result<()>) -> String {
        match result {
            Err(CoreError::Invalid(message)) => message,
            other => panic!("esperava recusa, obteve {other:?}"),
        }
    }

    #[test]
    fn without_grade_every_unmet_item_needs_a_justification_naming_it() {
        let items = [
            item("2", "effective_data_count", Some("I"), false),
            item("4", "extrapolation", None, false),
        ];
        let message = refusal(None, &items).expect("item 4 sem justificativa");
        assert!(message.contains("item 4 (Extrapolação)") && message.contains("não atendido"));
        let items = [
            item("2", "effective_data_count", Some("I"), false),
            item("4", "extrapolation", None, true),
        ];
        assert_eq!(refusal(None, &items), None);
    }

    #[test]
    fn items_below_the_final_grade_need_a_justification_even_when_framed() {
        let items = [
            item("5", "regressor_significance", Some("III"), false),
            item("6", "model_significance", Some("II"), false),
        ];
        let message = refusal(Some(FoundationGrade::Three), &items).expect("item 6 abaixo");
        assert!(message.contains("item 6") && message.contains("abaixo do grau final"));
        assert_eq!(refusal(Some(FoundationGrade::Two), &items), None);
    }

    #[test]
    fn paradigma_declarado_recusa_grau_ii_e_iii_no_item_1() {
        let paradigm = document(json!({"paradigm": {"kind": "virtual",
            "justification": "Avaliação do imóvel na condição de concluído."},
            "characterization": {"address": "Rua A", "registration": "", "documentaryDescription": "Doc.",
                "physicalDescription": "Projeto.", "occupation": "", "valueOrigins": {"area": "document"}}}));
        for grade in [FoundationGrade::Two, FoundationGrade::Three] {
            assert!(message(check(grade, &paradigm)).contains("Situação paradigma declarada"));
        }
        check(FoundationGrade::One, &paradigm).expect("Grau I continua escolha do profissional");
    }

    /// Table 1 item 1 Grade I is the paradigm situation (#155): without one declared, the real
    /// property has to be characterized as Grade II asks.
    #[test]
    fn grau_i_no_item_1_sem_paradigma_exige_o_imovel_real_caracterizado() {
        let judged = |document: &Document| {
            let judgment: ItemJudgment = serde_json::from_value(json!({"itemId": "1",
                "grade": "I", "justification": "", "references": [], "evidenceIds": []}))
            .expect("judgment");
            validate_item_requirements(&judgment, document, &document.subjects[0])
        };
        let mut bare = document(json!({"characterization": {"address": "Rua A",
            "registration": "", "documentaryDescription": "", "physicalDescription": " ",
            "occupation": ""}}));
        assert!(message(judged(&bare)).contains("situação paradigma"));
        bare.subjects[0].dossier.as_mut().expect("dossier").characterization.physical_description =
            "Três quartos.".into();
        bare.subjects[0].values.clear();
        assert!(message(judged(&bare)).contains("situação paradigma"));

        judged(&document(json!({}))).expect("imóvel real caracterizado");
        let paradigm = document(json!({"paradigm": {"kind": "virtual",
            "justification": "Avaliação do imóvel na condição de concluído."},
            "characterization": {"address": "", "registration": "", "documentaryDescription": "",
                "physicalDescription": "", "occupation": ""}}));
        judged(&paradigm).expect("paradigma declarado sustenta o Grau I");
    }

    #[test]
    fn grau_iii_no_item_1_exige_origem_de_cada_valor_e_recusa_hipotese() {
        let without = document(json!({}));
        check(FoundationGrade::Two, &without).expect("Grau II não exige origem");
        assert!(message(check(FoundationGrade::Three, &without)).contains("origem registrada"));

        let mut with_origin = without.clone();
        let dossier = with_origin.subjects[0].dossier.as_mut().expect("dossier");
        dossier.characterization.value_origins.insert("area".into(), ValueOrigin::Inspection);
        check(FoundationGrade::Three, &with_origin).expect("origem registrada");

        let dossier = with_origin.subjects[0].dossier.as_mut().expect("dossier");
        dossier
            .characterization
            .value_origins
            .insert("area".into(), ValueOrigin::ParadigmHypothesis);
        assert!(
            message(check(FoundationGrade::Three, &with_origin)).contains("hipótese do paradigma")
        );
    }
}
