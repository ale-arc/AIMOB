//! Laudo de cenários de renda e involutivo (R5): DOCX determinístico da análise de uma revisão
//! selada do caso. Apresenta os três cenários, as sensibilidades, a escolha justificada e suas
//! recusas, a memória integral de cada cenário e as identidades que permitem refazê-la.
//!
//! O envelope é conferido antes de qualquer byte: campos fechados, identidades, o selo do
//! resultado sobre a análise e o estado coerente com a elegibilidade. Enquanto a escolha tiver
//! recusas, o documento é rascunho de evidências e diz por quê; nenhum cenário vira promessa
//! estatística, e nenhum valor é adotado aqui.
use super::plain_docx::{facts, heading, package, paragraph};
use crate::{
    EngineError,
    canonical::canonical_hash,
    financial::income::scenarios::{
        AdoptionRefusal, Analysis, Difference, Dimension, Family, NatureKind, Published, Role,
    },
};
use serde_json::Value;

/// Identidade da montagem do laudo de cenários; independente da montagem do laudo comparativo.
pub const ASSEMBLY_VERSION: &str = "income-scenarios:1.0.0";
/// Estado enquanto a escolha tiver recusas: evidência, sem conclusão profissional.
pub const EVIDENCE_DRAFT: &str = "evidence_draft";
/// Estado de uma escolha sem recusa alguma.
pub const ADOPTION_RECORD: &str = "adoption_record";
const FIELDS: [&str; 8] = [
    "assemblyVersion",
    "state",
    "appraisalId",
    "revision",
    "documentHash",
    "engineVersion",
    "analysis",
    "resultHash",
];

fn invalid(message: &str) -> EngineError {
    EngineError::Domain(message.into())
}

fn digest(value: &Value) -> bool {
    value.as_str().is_some_and(|s| {
        s.len() == 64 && s.bytes().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
    })
}

fn identity(value: &Value) -> bool {
    value.as_str().is_some_and(|s| {
        s.len() == 36
            && s.bytes().enumerate().all(|(i, c)| {
                if [8, 13, 18, 23].contains(&i) {
                    c == b'-'
                } else {
                    c.is_ascii_digit() || (b'a'..=b'f').contains(&c)
                }
            })
    })
}

/// Estado que a elegibilidade da análise impõe ao documento.
pub fn state_of(analysis: &Analysis) -> &'static str {
    if analysis.adoption.adoption_eligible { ADOPTION_RECORD } else { EVIDENCE_DRAFT }
}

fn verify(wire: &Value) -> Result<Analysis, EngineError> {
    let closed = wire.as_object().is_some_and(|object| {
        object.len() == FIELDS.len() && FIELDS.iter().all(|key| object.contains_key(*key))
    });
    let sealed = canonical_hash(&wire["analysis"])
        .is_ok_and(|hash| wire["resultHash"].as_str() == Some(hash.as_str()));
    if !closed
        || wire["assemblyVersion"] != ASSEMBLY_VERSION
        || !identity(&wire["appraisalId"])
        || !wire["revision"].as_i64().is_some_and(|revision| revision > 0)
        || !digest(&wire["documentHash"])
        || !digest(&wire["resultHash"])
        || !wire["engineVersion"].as_str().is_some_and(|text| !text.trim().is_empty())
        || !sealed
    {
        return Err(invalid("Montagem de cenários diverge dos campos ou dos selos."));
    }
    let analysis: Analysis = serde_json::from_value(wire["analysis"].clone())
        .map_err(|_| invalid("Análise de cenários fora do contrato."))?;
    if wire["state"] != state_of(&analysis) {
        return Err(invalid("Estado do laudo de cenários diverge da elegibilidade da escolha."));
    }
    Ok(analysis)
}

fn family(family: Family) -> &'static str {
    match family {
        Family::Capitalization => "capitalização direta da renda",
        Family::Dcf => "fluxo de caixa descontado da renda",
        Family::Involutive => "método involutivo",
    }
}

fn nature(kind: NatureKind) -> &'static str {
    match kind {
        NatureKind::UrbanProperty => "imóvel urbano",
        NatureKind::HypotheticalUrbanLand => "terreno urbano com aproveitamento hipotético",
        NatureKind::AutonomousEnterprise => "empreendimento autônomo (NBR 14653-4)",
    }
}

fn role(role: Role) -> &'static str {
    match role {
        Role::Base => "base",
        Role::Adverse => "adverso",
        Role::Favorable => "favorável",
    }
}

fn dimension(dimension: Dimension) -> &'static str {
    match dimension {
        Dimension::Rate => "taxa",
        Dimension::RentOrPrice => "aluguel ou preço",
        Dimension::Vacancy => "vacância",
        Dimension::Default => "inadimplência",
        Dimension::Cost => "custos",
        Dimension::Recovery => "recuperações",
        Dimension::CashFlows => "fluxos do cronograma",
        Dimension::Absorption => "absorção",
        Dimension::Timing => "prazos",
        Dimension::Residual => "residual",
        Dimension::Acquisition => "encargos de aquisição",
    }
}

fn adoption_refusal(refusal: AdoptionRefusal) -> &'static str {
    match refusal {
        AdoptionRefusal::ContractNotQualified => {
            "contrato de cenários e da família sem qualificação executável"
        }
        AdoptionRefusal::NoChoice => "nenhum cenário escolhido",
        AdoptionRefusal::NoSensitivity => "nenhuma sensibilidade acompanha a decisão",
        AdoptionRefusal::Part4Required => {
            "empreendimento autônomo: exige a NBR 14653-4, fora deste contrato"
        }
        AdoptionRefusal::ChosenScenarioRefused => "o cenário escolhido tem recusas próprias",
    }
}

fn family_refusal(code: &str) -> &str {
    match code {
        "contract_not_qualified" => "contrato sem qualificação executável",
        "pending_premises" => "premissa material pendente de fonte",
        "stabilization_not_demonstrated" => "estabilização não demonstrada",
        "nonpositive_discount_rate" => "taxa de desconto zero ou negativa",
        "nonpositive_value" => "valor zero ou negativo",
        other => other,
    }
}

fn pt_br(amount: &str) -> String {
    let (sign, digits) = amount.strip_prefix('-').map_or(("", amount), |rest| ("-", rest));
    let (whole, fraction) = digits.split_once('.').unwrap_or((digits, ""));
    let mut grouped = String::new();
    for (index, ch) in whole.chars().rev().enumerate() {
        if index > 0 && index % 3 == 0 {
            grouped.push('.');
        }
        grouped.push(ch);
    }
    let whole: String = grouped.chars().rev().collect();
    if fraction.is_empty() { format!("{sign}{whole}") } else { format!("{sign}{whole},{fraction}") }
}

fn value_text(value: &Published) -> String {
    let shown = value.display2.as_deref().unwrap_or(&value.amount);
    let exact = if value.absolute_error_bound == "0" {
        "exato".to_owned()
    } else {
        format!("erro absoluto até {}", pt_br(&value.absolute_error_bound))
    };
    format!("R$ {} ({}; valor publicado {})", pt_br(shown), exact, pt_br(&value.amount))
}

fn difference_text(difference: &Difference) -> String {
    let shown = difference.display2.as_deref().unwrap_or(&difference.amount);
    let sign = match difference.sign {
        Some(_) => "",
        None => "; sinal não sustentado pelas pontas do erro",
    };
    format!(
        "R$ {} (erro absoluto até {}{sign})",
        pt_br(shown),
        pt_br(&difference.absolute_error_bound)
    )
}

fn list(items: impl IntoIterator<Item = String>) -> String {
    let items: Vec<String> = items.into_iter().collect();
    if items.is_empty() { "nenhuma".into() } else { items.join("; ") }
}

/// Confere o envelope e compõe o laudo de cenários.
pub fn render(wire: &Value) -> Result<Vec<u8>, EngineError> {
    let analysis = verify(wire)?;
    let mut body = String::new();
    heading(&mut body, &format!("Laudo de cenários — {}", family(analysis.family)));
    if analysis.adoption.adoption_eligible {
        paragraph(&mut body, "Escolha profissional sem recusas, sobre a revisão selada abaixo.");
    } else {
        paragraph(
            &mut body,
            &format!(
                "Rascunho de evidências: a escolha não é adotável. Recusas: {}. Este arquivo não constitui laudo profissional concluído.",
                list(analysis.adoption.refusals.iter().map(|r| adoption_refusal(*r).to_owned()))
            ),
        );
    }

    heading(&mut body, "Identidade e origem");
    for (label, key) in [
        ("Caso", "appraisalId"),
        ("Revisão selada", "revision"),
        ("Selo do documento", "documentHash"),
        ("Versão do motor", "engineVersion"),
        ("Selo do resultado", "resultHash"),
    ] {
        facts(&mut body, label, &wire[key]);
    }
    paragraph(&mut body, &format!("Selo da entrada: {}", analysis.input_hash));
    paragraph(
        &mut body,
        &format!(
            "Contrato de cenários: urban-income-scenarios@{} ({}). Contrato da família: {} ({}).",
            analysis.contract.version,
            analysis.contract.sha256,
            analysis.family_contract.version,
            analysis.family_contract.sha256
        ),
    );

    heading(&mut body, "Natureza econômica do objeto");
    paragraph(
        &mut body,
        &format!(
            "Classificação declarada: {}. Fonte: {}.",
            nature(analysis.economic_nature.kind),
            analysis.economic_nature.source.statement
        ),
    );

    heading(&mut body, "Cenários determinísticos");
    paragraph(
        &mut body,
        "Base, adverso e favorável não expressam probabilidade de ocorrência nem cobertura; não há intervalo de confiança nem média dos cenários.",
    );
    for scenario in &analysis.scenarios {
        paragraph(
            &mut body,
            &format!(
                "Cenário {} — {}. Justificativa: {}",
                role(scenario.role),
                scenario.name,
                scenario.justification
            ),
        );
        paragraph(&mut body, &format!("Valor: {}.", value_text(&scenario.value)));
        if let Some(difference) = &scenario.difference_from_base {
            paragraph(
                &mut body,
                &format!("Diferença para o base: {}.", difference_text(difference)),
            );
            paragraph(
                &mut body,
                &format!("Premissas alteradas: {}.", list(scenario.changed_premises.clone())),
            );
        }
        paragraph(
            &mut body,
            &format!(
                "Recusas da família: {}. Premissas pendentes: {}.",
                list(scenario.refusals.iter().map(|r| family_refusal(r).to_owned())),
                list(scenario.pending_premises.clone())
            ),
        );
    }

    heading(&mut body, "Sensibilidades individuais");
    paragraph(
        &mut body,
        "Cada sensibilidade altera só as premissas de uma dimensão sobre o base, mantendo as demais; a faixa é do avaliador, sem percentual universal.",
    );
    for sensitivity in &analysis.sensitivities {
        paragraph(
            &mut body,
            &format!(
                "{} ({}): valor {}; diferença para o base {}. Premissas alteradas: {}. Justificativa: {}",
                sensitivity.id,
                dimension(sensitivity.dimension),
                value_text(&sensitivity.value),
                difference_text(&sensitivity.difference_from_base),
                list(sensitivity.changed_premises.clone()),
                sensitivity.justification
            ),
        );
    }
    paragraph(
        &mut body,
        &format!(
            "Dimensões examinadas: {}. Dimensões pertinentes não examinadas: {}.",
            list(analysis.examined_dimensions.iter().map(|d| dimension(*d).to_owned())),
            list(analysis.pending_dimensions.iter().map(|d| dimension(*d).to_owned()))
        ),
    );

    heading(&mut body, "Escolha e responsabilidade");
    match &analysis.adoption.choice {
        None => paragraph(&mut body, "Nenhum cenário foi escolhido."),
        Some(choice) => {
            paragraph(
                &mut body,
                &format!(
                    "Cenário escolhido: {}. Justificativa: {}",
                    role(choice.scenario),
                    choice.justification
                ),
            );
            paragraph(
                &mut body,
                &format!(
                    "Responsável: {}, registro {}.",
                    choice.professional_name, choice.professional_registration
                ),
            );
        }
    }
    if let Some(value) = &analysis.adoption.chosen_value {
        paragraph(&mut body, &format!("Valor do cenário escolhido: {}.", value_text(value)));
    }
    paragraph(
        &mut body,
        &format!(
            "Recusas da escolha: {}. Recusas do cenário escolhido: {}.",
            list(analysis.adoption.refusals.iter().map(|r| adoption_refusal(*r).to_owned())),
            list(
                analysis
                    .adoption
                    .chosen_scenario_refusals
                    .iter()
                    .map(|r| family_refusal(r).to_owned())
            )
        ),
    );

    heading(&mut body, "Memória de cálculo dos cenários");
    for scenario in &analysis.scenarios {
        facts(&mut body, &format!("Cenário {}", role(scenario.role)), &scenario.memory);
    }
    for sensitivity in &analysis.sensitivities {
        facts(&mut body, &format!("Sensibilidade {}", sensitivity.id), &sensitivity.memory);
    }

    heading(&mut body, "Limitações");
    paragraph(
        &mut body,
        "Resultado zero ou negativo fica visível como diagnóstico e nunca é convertido em zero. Alterar premissas exige nova revisão do caso; esta análise permanece reproduzível pela revisão selada.",
    );
    paragraph(
        &mut body,
        "Qualificação do contrato, validação profissional, aprovação institucional e conformidade normativa integral permanecem pendentes e independentes deste documento.",
    );
    package(&body, "Laudo de cenários excede o orçamento documental.")
}
