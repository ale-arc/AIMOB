//! Limited arithmetic and descriptive effect, without statistical or professional eligibility.
use super::source_contract::{self as sources, *};
use crate::{EngineError, canonical::canonical_hash};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

fn protocol() -> Value {
    serde_json::from_str(include_str!(
        "../../../../protocols/urban-factor-homogenization/1.0.0.json"
    ))
    .expect("bundled homogenization protocol")
}
pub fn contract() -> Contract {
    contract_for("1.0.1").expect("current bundled homogenization contract")
}
pub fn contract_for(version: &str) -> Option<Contract> {
    let (protocol, schemas) = match version {
        "1.0.0" => (
            include_str!("../../../../protocols/urban-factor-homogenization/1.0.0.json"),
            include_str!("../../../../protocols/urban-factor-homogenization/schemas-1.0.0.json"),
        ),
        "1.0.1" => (
            include_str!("../../../../protocols/urban-factor-homogenization/1.0.1.json"),
            include_str!("../../../../protocols/urban-factor-homogenization/schemas-1.0.1.json"),
        ),
        _ => return None,
    };
    let protocol: Value = serde_json::from_str(protocol).expect("bundled protocol");
    let schemas: Value = serde_json::from_str(schemas).expect("bundled schemas");
    Some(Contract {
        version: version.into(),
        sha256: canonical_hash(&json!({"protocol":protocol,"schemas":schemas}))
            .expect("finite bundled contract"),
    })
}
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub sources_contract: Contract,
    pub homogenization_contract: Contract,
    pub preparation: Preparation,
    pub attribute_units: BTreeMap<String, String>,
    pub text_keys: Vec<String>,
}
pub fn prepare(wire: &Value) -> Result<Request, EngineError> {
    let request = Request::deserialize(wire)?;
    if contract_for(&request.homogenization_contract.version).as_ref()
        != Some(&request.homogenization_contract)
    {
        return Err(EngineError::Domain("Contrato de matemática limitada desconhecido.".into()));
    }
    sources::validate_sources(&request.sources_contract, &request.preparation.source_versions)?;
    validate_preparation(&request)?;
    Ok(request)
}
fn invalid(message: &str) -> EngineError {
    EngineError::Domain(message.into())
}
fn justified(value: &str) -> bool {
    (10..=4000).contains(&value.trim().chars().count())
}
fn projected_sample(preparation: &Preparation) -> Value {
    sources::canonical_sample_projection(&preparation.elements)
}
fn validate_preparation(request: &Request) -> Result<(), EngineError> {
    let preparation = &request.preparation;
    let fail = invalid;
    let date_of_case = date(&preparation.reference_date)?;
    if preparation.subject_id.is_empty()
        || preparation.reference.id.is_empty()
        || !justified(&preparation.reference.justification)
        || matches!(preparation.reference.kind, ReferenceKind::AppraisedProperty)
            && preparation.reference.id != preparation.subject_id
        || matches!(preparation.reference.kind, ReferenceKind::ParadigmSituation)
            && preparation.reference.id == preparation.subject_id
    {
        return Err(fail("Identidade/condição da referência incoerente ou não justificada."));
    }
    let keys: BTreeSet<_> = request.text_keys.iter().collect();
    if keys.len() != request.text_keys.len()
        || keys
            .iter()
            .any(|key| key.trim().is_empty() || request.attribute_units.contains_key(*key))
        || preparation.context_keys.region_key == preparation.context_keys.typology_key
        || [&preparation.context_keys.region_key, &preparation.context_keys.typology_key]
            .iter()
            .any(|key| !keys.contains(key))
    {
        return Err(fail("Contexto exige chaves textuais distintas, declaradas e habilitadas."));
    }
    let (base, _, base_unit) = preparation
        .price_basis
        .category
        .base()
        .ok_or_else(|| fail("Categoria sem base explícita."))?;
    if request.attribute_units.get(base).map(String::as_str) != Some(base_unit)
        || request.attribute_units.get(&preparation.price_basis.dependent_key)
            != Some(&preparation.price_basis.unit)
        || preparation
            .price_basis
            .category
            .units()
            .is_none_or(|(unit, _)| unit != preparation.price_basis.unit)
        || preparation.reference.values.get(base).copied()
            != Some(preparation.price_basis.reference_base)
        || !preparation.price_basis.reference_base.is_finite()
        || preparation.price_basis.reference_base <= 0.0
    {
        return Err(fail("Unidade/base dos preços ou referência incoerente com a declaração."));
    }
    if canonical_hash(&projected_sample(preparation)).map_err(EngineError::Canonicalization)?
        != preparation.canonical_sample_hash
    {
        return Err(fail("A amostra preparada diverge do hash canônico de Comparable."));
    }
    let mut ids = BTreeSet::new();
    let mut publications = BTreeSet::new();
    for source in &preparation.source_versions {
        let assessed = assess_application(&source.document, &source.evidence_snapshots);
        if source.source_id.is_empty()
            || source.version == 0
            || !publications.insert((&source.source_id, source.version))
            || source.application.state != assessed.state
            || source.application.reasons != assessed.reasons
            || source.scientific_qualification != ScientificQualification::not_established()
            || (source.scope == Scope::Organization && source.appraisal_id.is_some())
            || (source.scope == Scope::Case
                && source.appraisal_id.as_deref().is_none_or(str::is_empty))
        {
            return Err(fail("Publicação/resolução documental da fonte incoerente."));
        }
    }
    for element in &preparation.elements {
        if element.id.trim().is_empty()
            || !ids.insert(&element.id)
            || element.observed_value
                != element.values.get(&preparation.price_basis.dependent_key).copied()
            || element.base_value != element.values.get(base).copied()
        {
            return Err(fail("IDs ou preços/base duplicados não correspondem à amostra canônica."));
        }
        if element.excluded {
            if !justified(&element.justification) {
                return Err(fail("Excluído exige justificativa do estado auditado."));
            }
            continue;
        }
        if element.observed_value.is_none_or(|value| !value.is_finite() || value <= 0.0)
            || element.base_value.is_none_or(|value| !value.is_finite() || value <= 0.0)
            || !matches!(element.data_nature.as_deref(), Some("offer" | "transaction"))
            || element.source.trim().is_empty()
            || date(element.collected_at.as_deref().unwrap_or_default())? > date_of_case
        {
            return Err(fail("Comparável ativo sem preço/base/natureza/data/origem coerentes."));
        }
        let assignment =
            element.assignment.as_ref().ok_or_else(|| fail("Assignment próprio ausente."))?;
        if assignment.element_id != element.id
            || !justified(&assignment.offer.justification)
            || !assignment.offer.value.is_finite()
            || assignment.offer.value <= 0.0
        {
            return Err(fail("Assignment/oferta individual incoerente ou sem motivo explícito."));
        }
        let mut characteristics = BTreeSet::new();
        for factor in &assignment.factors {
            if !characteristics.insert(&factor.characteristic_key)
                || !factor.value.is_finite()
                || factor.value < 0.0
            {
                return Err(fail("Característica repetida ou fator negativo/não finito."));
            }
            let source = preparation
                .source_versions
                .iter()
                .find(|source| {
                    source.source_id == factor.source_ref.source_id
                        && source.version == factor.source_ref.version
                        && source.hash == factor.source_ref.hash
                })
                .ok_or_else(|| fail("SourceRef não corresponde a versão/hash resolvidos."))?;
            let field = source
                .document
                .application_field
                .characteristics
                .iter()
                .find(|field| field.key == factor.characteristic_key)
                .ok_or_else(|| fail("Característica fora do campo da fonte."))?;
            if factor.value < field.minimum || factor.value > field.maximum {
                return Err(fail("Fator fora do campo declarado da fonte."));
            }
            for (key, supported) in [
                (&preparation.context_keys.region_key, &source.document.application_field.regions),
                (
                    &preparation.context_keys.typology_key,
                    &source.document.application_field.typologies,
                ),
            ] {
                for texts in [&preparation.reference.texts, &element.texts] {
                    if !supported.is_empty()
                        && texts.get(key).is_none_or(|value| {
                            value.trim().is_empty() || !supported.contains(value)
                        })
                    {
                        return Err(fail(
                            "Referência/comparável fora da região ou tipologia declaradas.",
                        ));
                    }
                }
            }
            match &field.input_field {
                Some(InputField::Numeric { unit, minimum, maximum }) => {
                    if request.attribute_units.get(&factor.characteristic_key) != Some(unit) {
                        return Err(fail("Unidade do atributo difere do domínio da fonte."));
                    }
                    for values in [&preparation.reference.values, &element.values] {
                        if values.get(&factor.characteristic_key).is_none_or(|value| {
                            !value.is_finite() || value < minimum || value > maximum
                        }) {
                            return Err(fail("Atributo fora do domínio numérico da fonte."));
                        }
                    }
                }
                Some(InputField::Text { values }) => {
                    if !request.text_keys.contains(&factor.characteristic_key) {
                        return Err(fail("Atributo textual não declarado/habilitado."));
                    }
                    for texts in [&preparation.reference.texts, &element.texts] {
                        if texts
                            .get(&factor.characteristic_key)
                            .is_none_or(|value| !values.contains(value))
                        {
                            return Err(fail("Atributo fora do domínio textual da fonte."));
                        }
                    }
                }
                None => {} // Pending is preserved as unavailable mathematics, never application.
            }
            validate_period(preparation, element, &source.document)?;
        }
    }
    Ok(())
}
fn validate_period(
    preparation: &Preparation,
    element: &CanonicalElement,
    source: &SourceDocument,
) -> Result<(), EngineError> {
    let case = date(&preparation.reference_date)?;
    let collected = date(element.collected_at.as_deref().unwrap_or_default())?;
    if !source.application_field.valid_from.is_empty()
        && !source.application_field.valid_until.is_empty()
    {
        let from = date(&source.application_field.valid_from)?;
        let until = date(&source.application_field.valid_until)?;
        if from > until || [case, collected].iter().any(|value| *value < from || *value > until) {
            return Err(invalid("Período do dado/caso fora do campo da fonte."));
        }
    }
    if !source.reviewed_at.is_empty() {
        let reviewed = date(&source.reviewed_at)?;
        let rules: Value = serde_json::from_str(include_str!(
            "../../../../protocols/urban-factor-sources/1.0.0.json"
        ))
        .expect("bundled source rules");
        let year = reviewed.0
            + rules["rules"]["reviewMaximumCivilYears"].as_i64().expect("civil limit") as i32;
        let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
        let day = if reviewed.1 == 2 && reviewed.2 == 29 && !leap { 28 } else { reviewed.2 };
        if reviewed > case || case > (year, reviewed.1, day) {
            return Err(invalid("Revisão futura ou fora do prazo civil da fonte."));
        }
        if !source.ascertained_at.is_empty() && date(&source.ascertained_at)? > reviewed {
            return Err(invalid("Apuração posterior à revisão da fonte."));
        }
    }
    Ok(())
}
#[derive(Clone, Debug)]
pub struct ResultMeaning {
    pub subject_property_id: String,
}
pub fn recognize(wire: &Value) -> Result<ResultMeaning, EngineError> {
    let input = json!({"sources_contract":wire["sources_contract"],"homogenization_contract":wire["homogenization_contract"],
        "preparation":wire["preparation"],"attribute_units":wire["attribute_units"],"text_keys":wire["text_keys"]});
    let request = prepare(&input)?;
    if execute(&request, input)? != *wire {
        return Err(EngineError::Domain(
            "Matemática limitada diverge dos insumos e limites congelados.".into(),
        ));
    }
    Ok(ResultMeaning { subject_property_id: request.preparation.subject_id })
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Contribution {
    characteristic_key: String,
    value: f64,
    delta: String,
    source_ref: SourceRef,
    isolated_homogenized_value: f64,
    price_contribution: f64,
}
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Row {
    element_id: String,
    observed_value: f64,
    offer: Offer,
    offer_adjusted_value: f64,
    factors: Vec<Contribution>,
    additive_multiplier: String,
    combined_multiplier: f64,
    homogenized_value: f64,
}
fn coefficient(value: f64) -> Result<Decimal, String> {
    let decimal = Decimal::from_str_exact(&value.to_string()).map_err(|_| {
        "Coeficiente não representável em escala28/magnitude96bits, sem arredondamento.".to_string()
    })?;
    let rules = protocol();
    if decimal.scale() as u64
        > rules["rules"]["maximumCoefficientScale"].as_u64().expect("scale limit")
        || decimal.mantissa().unsigned_abs()
            > (1_u128
                << rules["rules"]["coefficientMantissaBits"].as_u64().expect("mantissa limit"))
                - 1
    {
        return Err("Coeficiente excede o domínio numérico da folha.".into());
    }
    Ok(decimal)
}
fn add(left: Decimal, right: Decimal) -> Result<Decimal, String> {
    let scale = left.scale().max(right.scale());
    let aligned =
        |value: Decimal| value.mantissa().checked_mul(10_i128.checked_pow(scale - value.scale())?);
    let result = aligned(left)
        .and_then(|left| aligned(right).and_then(|right| left.checked_add(right)))
        .and_then(|mantissa| Decimal::try_from_i128_with_scale(mantissa, scale).ok());
    result.ok_or_else(|| {
        "Parcela ou soma não representável em decimal exato; não arredondada.".into()
    })
}
fn floating(value: Decimal) -> f64 {
    value.to_string().parse().expect("96-bit decimal fits finite f64")
}
fn positive(value: f64, name: &str) -> Result<f64, String> {
    if !value.is_finite() || value <= 0.0 {
        Err(format!("{name} não é positivo/representável; sem zero imputado."))
    } else {
        Ok(value)
    }
}
fn rows(request: &Request) -> Result<Vec<Row>, String> {
    let mut rows = Vec::new();
    for element in request.preparation.elements.iter().filter(|element| !element.excluded) {
        let observed =
            positive(element.observed_value.ok_or("Preço observado ausente.")?, "Preço")?;
        let assignment =
            element.assignment.as_ref().ok_or("Oferta/ajustes individuais ausentes.")?;
        let offer_adjusted = positive(observed * assignment.offer.value, "Preço após oferta")?;
        let mut multiplier = Decimal::ONE;
        let mut factors = Vec::new();
        for factor in &assignment.factors {
            let source = request
                .preparation
                .source_versions
                .iter()
                .find(|source| {
                    source.source_id == factor.source_ref.source_id
                        && source.version == factor.source_ref.version
                        && source.hash == factor.source_ref.hash
                })
                .ok_or("SourceRef não resolvido para a aplicação matemática.")?;
            let field = source
                .document
                .application_field
                .characteristics
                .iter()
                .find(|field| field.key == factor.characteristic_key)
                .ok_or("Característica da fonte ausente.")?;
            if source.application.state != ApplicationState::Documented
                || field.input_field.is_none()
            {
                return Err(format!(
                    "Fonte {} v{} pendente ou sem domínio do atributo conhecido; matemática indisponível: {}",
                    source.source_id,
                    source.version,
                    source.application.reasons.join(" ")
                ));
            }
            let delta = add(coefficient(factor.value)?, -Decimal::ONE)?;
            multiplier = add(multiplier, delta)?;
            let isolated = offer_adjusted * factor.value;
            if !isolated.is_finite() || isolated < 0.0 || (factor.value != 0.0 && isolated == 0.0) {
                return Err(
                    "Preço isolado não representável; zero declarado difere de underflow.".into()
                );
            }
            let contribution = offer_adjusted * floating(delta);
            if !contribution.is_finite() || (delta != Decimal::ZERO && contribution == 0.0) {
                return Err("Contribuição isolada não representável; sem zero fabricado.".into());
            }
            factors.push(Contribution {
                characteristic_key: factor.characteristic_key.clone(),
                value: factor.value,
                delta: delta.normalize().to_string(),
                source_ref: factor.source_ref.clone(),
                isolated_homogenized_value: isolated,
                price_contribution: contribution,
            });
        }
        let multiplier_float = positive(floating(multiplier), "Multiplicador aditivo")?;
        let combined =
            positive(assignment.offer.value * multiplier_float, "Multiplicador com oferta")?;
        let homogenized = positive(offer_adjusted * multiplier_float, "Preço homogeneizado")?;
        rows.push(Row {
            element_id: element.id.clone(),
            observed_value: observed,
            offer: assignment.offer.clone(),
            offer_adjusted_value: offer_adjusted,
            factors,
            additive_multiplier: multiplier.normalize().to_string(),
            combined_multiplier: combined,
            homogenized_value: homogenized,
        });
    }
    if rows.is_empty() {
        return Err("Nenhum comparável ativo para examinar.".into());
    }
    Ok(rows)
}
fn unavailable(ids: &[String], reasons: &[String], mean: Option<f64>) -> Value {
    json!({"state":"unavailable","reasons":reasons,"elementIds":ids,"count":ids.len(),"mean":mean,
        "sampleVariance":null,"sampleStandardDeviation":null,"coefficientOfVariationPercent":null})
}
fn dispersion(ids: &[String], values: &[f64], counterfactual: bool) -> Value {
    if values.len() != ids.len()
        || values
            .iter()
            .any(|value| !value.is_finite() || *value < 0.0 || (!counterfactual && *value == 0.0))
        || values.is_empty()
    {
        return unavailable(
            ids,
            &["Preço ausente/inválido impede comparar o conjunto integral.".into()],
            None,
        );
    }
    let scale = values.iter().copied().fold(0.0, f64::max);
    let mean = if scale == 0.0 {
        0.0
    } else {
        values.iter().map(|value| value / scale).sum::<f64>() / values.len() as f64 * scale
    };
    if values.len() < 2 {
        return unavailable(
            ids,
            &["Variância amostral exige ao menos dois preços.".into()],
            Some(mean),
        );
    }
    let deviations: Vec<_> = values.iter().map(|value| value - mean).collect();
    let deviation_scale = deviations.iter().map(|value| value.abs()).fold(0.0, f64::max);
    let deviation = if deviation_scale == 0.0 {
        0.0
    } else {
        (deviations.iter().map(|value| (value / deviation_scale).powi(2)).sum::<f64>()
            / (values.len() - 1) as f64)
            .sqrt()
            * deviation_scale
    };
    let variance = deviation * deviation;
    if mean == 0.0 {
        return json!({"state":"unavailable","reasons":["CV não definido em contrafactual de média zero; zero representável não é underflow."],
            "elementIds":ids,"count":ids.len(),"mean":0.0,"sampleVariance":variance,"sampleStandardDeviation":deviation,"coefficientOfVariationPercent":null});
    }
    let cv = 100.0 * (deviation / mean);
    if !mean.is_finite()
        || !variance.is_finite()
        || !deviation.is_finite()
        || !cv.is_finite()
        || (deviation_scale > 0.0 && (deviation == 0.0 || variance == 0.0))
    {
        return unavailable(
            ids,
            &["Dispersão não representável em f64; sem variância zero fabricada.".into()],
            mean.is_finite().then_some(mean),
        );
    }
    json!({"state":"computed","reasons":[],"elementIds":ids,"count":ids.len(),"mean":mean,
        "sampleVariance":variance,"sampleStandardDeviation":deviation,"coefficientOfVariationPercent":cv})
}
fn interval_check(rows: Option<&[Row]>, bounds: &Value, reasons: &[String]) -> Value {
    let lower = Decimal::from_str_exact(bounds["lower"].as_str().expect("lower bound"))
        .expect("decimal bound");
    let upper = Decimal::from_str_exact(bounds["upper"].as_str().expect("upper bound"))
        .expect("decimal bound");
    if let Some(rows) = rows {
        let violations: Vec<_> = rows
            .iter()
            .filter(|row| {
                let multiplier =
                    Decimal::from_str_exact(&row.additive_multiplier).expect("calculated decimal");
                multiplier < lower || multiplier > upper
            })
            .map(|row| row.element_id.clone())
            .collect();
        json!({"state":"computed","lower":bounds["lower"],"upper":bounds["upper"],"satisfied":violations.is_empty(),"violatingIds":violations,"reasons":[]})
    } else {
        json!({"state":"unavailable","lower":bounds["lower"],"upper":bounds["upper"],"satisfied":null,"violatingIds":[],"reasons":reasons})
    }
}
pub(crate) fn execute(request: &Request, wire: Value) -> Result<Value, EngineError> {
    let input_hash = canonical_hash(&wire).map_err(EngineError::Canonicalization)?;
    let preparation = &request.preparation;
    let historical = request.homogenization_contract.version == "1.0.0";
    let ids: Vec<_> = preparation
        .elements
        .iter()
        .filter(|element| !element.excluded)
        .map(|element| element.id.clone())
        .collect();
    let all_ids: Vec<_> = preparation.elements.iter().map(|element| element.id.clone()).collect();
    let original_prices: Vec<_> = preparation
        .elements
        .iter()
        .filter(|element| !element.excluded)
        .filter_map(|element| element.observed_value)
        .collect();
    let original = dispersion(&ids, &original_prices, historical);
    let all_prices: Vec<_> =
        preparation.elements.iter().filter_map(|element| element.observed_value).collect();
    let calculated = rows(request);
    let (rows, reasons) = match calculated {
        Ok(rows) => (Some(rows), Vec::new()),
        Err(reason) => (None, vec![reason]),
    };
    let (homogenization, offered, homogenized, isolated) = if let Some(rows) = &rows {
        let offer_values: Vec<_> = rows.iter().map(|row| row.offer_adjusted_value).collect();
        let final_values: Vec<_> = rows.iter().map(|row| row.homogenized_value).collect();
        let keys: BTreeSet<_> = rows
            .iter()
            .flat_map(|row| row.factors.iter().map(|factor| factor.characteristic_key.clone()))
            .collect();
        let isolated: Vec<_> = keys.iter().map(|key| {
            let prices: Vec<_> = rows.iter().map(|row| {
                let applied = row.factors.iter().find(|factor| factor.characteristic_key == *key);
                (row.element_id.clone(), applied.map_or(row.offer_adjusted_value, |factor| factor.isolated_homogenized_value), applied.is_some())
            }).collect();
            let values: Vec<_> = prices.iter().map(|(_, value, _)| *value).collect();
            json!({"characteristicKey":key,"prices":prices.iter().map(|(id,value,applied)|json!({"elementId":id,"value":value,"applied":applied})).collect::<Vec<_>>(),"dispersion":dispersion(&ids,&values,true)})
        }).collect();
        (
            json!({"state":"computed","reasons":[],"elements":rows}),
            dispersion(&ids, &offer_values, historical),
            dispersion(&ids, &final_values, historical),
            isolated,
        )
    } else {
        (
            json!({"state":"unavailable","reasons":reasons,"elements":[]}),
            unavailable(&ids, &reasons, None),
            unavailable(&ids, &reasons, None),
            Vec::new(),
        )
    };
    let rules = protocol();
    let limits = &rules["rules"]["adjustmentIntervals"];
    let small = ids.len()
        < limits["smallSample"]["maximumCountExclusive"].as_u64().expect("small sample limit")
            as usize;
    let checks: Vec<_> = ["III", "II", "I"]
        .iter()
        .map(|grade| {
            interval_check(
                rows.as_deref(),
                if small { &limits["smallSample"] } else { &limits[*grade] },
                &reasons,
            )
        })
        .collect();
    let mut alerts = Vec::new();
    if let Some(rows) = &rows {
        let b22 = &rules["rules"]["b22"];
        let lower = Decimal::from_str_exact(b22["lower"].as_str().expect("b22 lower"))
            .expect("decimal bound");
        let upper = Decimal::from_str_exact(b22["upper"].as_str().expect("b22 upper"))
            .expect("decimal bound");
        for row in rows {
            for factor in &row.factors {
                let value = coefficient(factor.value).expect("calculated coefficient");
                if value < lower || value > upper {
                    alerts.push(json!({"elementId":row.element_id,"characteristicKey":factor.characteristic_key,"value":factor.value,"sourceRef":factor.source_ref,
                        "lower":b22["lower"],"upper":b22["upper"],"referenceId":b22["referenceId"],"reason":"Fator isolado fora de B.2.2: alerta sem exclusão, bloqueio ou aprovação automática."}));
                }
            }
        }
    }
    drop(rows);
    let original_all_recorded = dispersion(&all_ids, &all_prices, historical);
    let mut analysis = json!({"priceBasis":preparation.price_basis});
    let fields = analysis.as_object_mut().expect("analysis object");
    fields.insert("activeIds".into(), ids.into());
    fields.insert("original".into(), original.clone());
    fields.insert("offerAdjusted".into(), offered);
    fields.insert("isolated".into(), Value::Array(isolated));
    fields.insert("homogenized".into(), homogenized);
    let mut exclusion = json!({"excludedIds":preparation.elements.iter().filter(|element|element.excluded).map(|element|element.id.clone()).collect::<Vec<_>>(),"reason":"Descrição do estado auditado; sem gerar ou confirmar exclusões/reintroduções."});
    let fields = exclusion.as_object_mut().expect("exclusion object");
    fields.insert("allRecordedIds".into(), all_ids.into());
    fields.insert("originalAllRecorded".into(), original_all_recorded);
    fields.insert("originalActive".into(), original);
    let mut normative = json!({"profile":rules["normativeProfile"],"adjustmentIntervals":{"referenceId":limits["referenceId"],"itemId":limits["itemId"],"smallSampleOverride":small,"III":checks[0],"II":checks[1],"I":checks[2]}});
    normative
        .as_object_mut()
        .expect("normative object")
        .insert("b22Alerts".into(), Value::Array(alerts));
    let mut result = wire;
    let fields = result.as_object_mut().expect("prepared homogenization command object");
    fields.insert("engine_version".into(), json!(if historical { "2.1.0" } else { "2.1.1" }));
    fields.insert("input_hash".into(), json!(input_hash));
    fields.insert("subject_property_id".into(), json!(preparation.subject_id));
    fields.insert("classification".into(), json!("limited_homogenization"));
    fields.insert("homogenization".into(), homogenization);
    fields.insert("analysis".into(), analysis);
    fields.insert("exclusionEffect".into(), exclusion);
    fields.insert("normativeComponents".into(), normative);
    fields.insert(
        "scientificQualification".into(),
        json!(ScientificQualification::not_established()),
    );
    fields.insert("eligibility".into(), json!({"homogenization":false,"precision":false,"adoption":false,"reasons":["Matemática descritiva limitada não qualifica a fonte, o procedimento ou a adoção; IC próprio não publicado."]}));
    Ok(result)
}
