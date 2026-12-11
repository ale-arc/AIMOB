//! Validação do pedido de tratamento por fatores antes de qualquer cálculo: amostra,
//! fatores declarados, saneamento, fontes e prazos de revisão. Nada aqui homogeneíza.

use std::collections::{BTreeMap, HashSet};

use super::engine::FactorEngineError;
use super::models::{FactorTreatmentRequest, SubjectKind, validate_no_o2_parity_claim};

fn parse_date(date_str: &str) -> Option<(i32, u32, u32)> {
    let parts: Vec<&str> = date_str.split('-').collect();
    if parts.len() != 3 {
        return None;
    }
    let year = parts[0].parse().ok()?;
    let month = parts[1].parse().ok()?;
    let day = parts[2].parse().ok()?;
    Some((year, month, day))
}

fn anniversary(date_str: &str, years: i32) -> Option<String> {
    let (year, month, day) = parse_date(date_str)?;
    let target_year = year + years;
    let target_day = if month == 2 && day == 29 {
        // Leap year day 29 rolled back to 28 in non-leap year
        let is_leap = (target_year % 4 == 0 && target_year % 100 != 0) || (target_year % 400 == 0);
        if is_leap { 29 } else { 28 }
    } else {
        day
    };
    Some(format!("{target_year:04}-{month:02}-{target_day:02}"))
}

pub fn validate_request(req: &FactorTreatmentRequest) -> Result<(), FactorEngineError> {
    // 1. Guard against any O2 parity claim
    let val =
        serde_json::to_value(req).map_err(|e| FactorEngineError::Validation(e.to_string()))?;
    validate_no_o2_parity_claim(&val).map_err(FactorEngineError::O2ParityForbidden)?;

    // 2. Minimum sample count
    if req.elements.len() < 3 {
        return Err(FactorEngineError::Validation(
            "O tratamento por fatores exige ao menos 3 elementos.".to_string(),
        ));
    }

    // 3. Elements unique ids
    let mut element_ids = HashSet::new();
    for element in &req.elements {
        if !element_ids.insert(&element.id) {
            return Err(FactorEngineError::Validation(
                "Os elementos da amostra repetem identificador.".to_string(),
            ));
        }
        if element.observed_unit_price <= 0.0 || !element.observed_unit_price.is_finite() {
            return Err(FactorEngineError::Validation(format!(
                "O elemento {} declara preço unitário observado inválido.",
                element.id
            )));
        }
        let mut factor_names = HashSet::new();
        for f in &element.factors {
            if !factor_names.insert(&f.name) {
                return Err(FactorEngineError::Validation(format!(
                    "O elemento {} repete o fator declarado.",
                    element.id
                )));
            }
            if f.value <= 0.0 || !f.value.is_finite() {
                return Err(FactorEngineError::Validation(format!(
                    "O fator {} do elemento {} deve ser maior que zero.",
                    f.name, element.id
                )));
            }
        }
    }

    // 4. Subject validation
    match req.subject.kind {
        SubjectKind::AppraisedProperty => {
            if req.subject.identifier.as_ref().map(|s| s.trim().is_empty()).unwrap_or(true) {
                return Err(FactorEngineError::Validation(
                    "O avaliando real exige a sua identidade declarada.".to_string(),
                ));
            }
            if req.subject.justification.is_some() {
                return Err(FactorEngineError::Validation(
                    "A justificativa de paradigma não cabe a um avaliando real.".to_string(),
                ));
            }
        }
        SubjectKind::ParadigmSituation => {
            if req.subject.justification.as_ref().map(|s| s.trim().is_empty()).unwrap_or(true) {
                return Err(FactorEngineError::Validation(
                    "A situação paradigma exige justificativa declarada.".to_string(),
                ));
            }
            if req.subject.identifier.is_some() {
                return Err(FactorEngineError::Validation(
                    "A situação paradigma não possui identidade de avaliando.".to_string(),
                ));
            }
        }
    }

    // 5. Offer factor validation
    if req.offer_factor.value <= 0.0 || !req.offer_factor.value.is_finite() {
        return Err(FactorEngineError::Validation(
            "O fator oferta deve ser maior que zero.".to_string(),
        ));
    }
    if req.offer_factor.value != 1.0
        && req.offer_factor.justification.as_ref().map(|s| s.trim().is_empty()).unwrap_or(true)
    {
        return Err(FactorEngineError::Validation(
            "O fator oferta diferente de 1,00 exige justificativa declarada.".to_string(),
        ));
    }
    if req.offer_factor.value == 1.0 && req.offer_factor.justification.is_some() {
        return Err(FactorEngineError::Validation(
            "O fator oferta neutro não aplica desconto e não comporta justificativa.".to_string(),
        ));
    }

    // 6. Sanitation choice validation
    match req.sanitation.criterion.as_str() {
        "mean_confidence_interval" => {
            let Some(level) = req.sanitation.confidence_level else {
                return Err(FactorEngineError::Validation(
                    "O saneamento pelo intervalo da média exige o nível de confiança declarado."
                        .to_string(),
                ));
            };
            if !(0.50..=0.99).contains(&level) {
                return Err(FactorEngineError::Validation(
                    "O nível de confiança deve estar entre 0,50 e 0,99.".to_string(),
                ));
            }
        }
        "chauvenet" => {
            if req.sanitation.confidence_level.is_some() {
                return Err(FactorEngineError::Validation(
                    "O critério chauvenet não consome nível de confiança; declará-lo o tornaria inerte.".to_string(),
                ));
            }
        }
        other => {
            return Err(FactorEngineError::Validation(format!(
                "Critério de saneamento desconhecido: {other}"
            )));
        }
    }

    // 7. Profile classification and document requirements
    let classification =
        req.profile.get("classification").and_then(|v| v.as_str()).unwrap_or("official");
    if classification == "custom" && req.profile_document.is_none() {
        return Err(FactorEngineError::Validation(
            "Um perfil personalizado exige o seu documento verificável.".to_string(),
        ));
    }
    if classification == "official" && req.profile_document.is_some() {
        return Err(FactorEngineError::Validation(
            "O documento de um perfil oficial é carregado somente pelo servidor.".to_string(),
        ));
    }

    // 8. Sources provenance and application field
    let mut source_ids = HashSet::new();
    let mut sources_map = BTreeMap::new();
    for src in &req.sources {
        if !source_ids.insert(&src.id) {
            return Err(FactorEngineError::Validation(format!(
                "A fonte {} está declarada mais de uma vez.",
                src.id
            )));
        }
        sources_map.insert(&src.id, src);

        // Required origin attributes
        match src.origin.as_str() {
            "technical_entity" => {
                let required = ["criteria", "entity", "region", "validity"];
                for req_key in required {
                    if !src.attributes.contains_key(req_key)
                        || src.attributes[req_key].trim().is_empty()
                    {
                        return Err(FactorEngineError::Validation(format!(
                            "A proveniência da fonte {} deve declarar exatamente criteria, entity, region, validity.",
                            src.id
                        )));
                    }
                }
            }
            "report_author_study" => {
                let required = ["calculations", "methodology", "sampling"];
                for req_key in required {
                    if !src.attributes.contains_key(req_key)
                        || src.attributes[req_key].trim().is_empty()
                    {
                        return Err(FactorEngineError::Validation(format!(
                            "A proveniência da fonte {} deve declarar exatamente calculations, methodology, sampling.",
                            src.id
                        )));
                    }
                }
            }
            other => {
                return Err(FactorEngineError::Validation(format!(
                    "A fonte {} declara origem que o perfil não reconhece: {other}.",
                    src.id
                )));
            }
        }

        // Review deadline (4 years)
        if anniversary(&src.reviewed_at, 4)
            .is_some_and(|anniv| anniv.as_str() < req.reference_date.as_str())
        {
            return Err(FactorEngineError::Validation(format!(
                "A fonte {} foi revista há mais de 4 anos em relação à data de referência.",
                src.id
            )));
        }

        // Application field match
        if src.application_field.typology != req.subject.typology {
            return Err(FactorEngineError::Validation(format!(
                "A fonte {} vale para a tipologia {}, e o avaliando é {}.",
                src.id, src.application_field.typology, req.subject.typology
            )));
        }
        if src.application_field.region != req.subject.region {
            return Err(FactorEngineError::Validation(format!(
                "A abrangência regional da fonte {} não alcança {}.",
                src.id, req.subject.region
            )));
        }
        if src.application_field.valid_until.as_str() < req.reference_date.as_str() {
            return Err(FactorEngineError::Validation(format!(
                "A validade da fonte {} expirou antes da data de referência.",
                src.id
            )));
        }
    }

    // 9. Element factors source references and characteristics
    for element in &req.elements {
        for factor in &element.factors {
            let source = sources_map.get(&factor.source_id).ok_or_else(|| {
                FactorEngineError::Validation(format!(
                    "O fator {} do elemento {} aponta para a fonte {}, que não foi declarada.",
                    factor.name, element.id, factor.source_id
                ))
            })?;
            if !source.application_field.characteristics.contains(&factor.name) {
                return Err(FactorEngineError::Validation(format!(
                    "O fator {} está fora do campo de aplicação da fonte {}.",
                    factor.name, source.id
                )));
            }
        }
    }

    Ok(())
}
