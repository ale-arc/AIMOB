//! Laudo do método evolutivo (C3): DOCX determinístico da análise de uma revisão selada.
//! Apresenta os cenários, a conta VI = (VT + CB) × FC de cada um, a origem do terreno, a natureza
//! do fator, as Tabelas 10/11, a escolha e suas recusas, com a memória integral do terreno, do
//! fator e do custo de reedição. Enquanto a escolha tiver recusas, é rascunho de evidências.
use super::cost_depreciation_document::{grade, money, reedition_sections};
use super::plain_docx::{facts, heading, package, paragraph};
use super::sealed_analysis::{Reportable, identities, list, open, pt_br};
use crate::{
    EngineError,
    financial::cost::{
        depreciation::Reedition,
        evolutive::{
            AdoptionRefusal, Analysis, ChangedPremise, FactorNature, Refusal, ScenarioResult,
            framing::{FramingState, Topic},
        },
    },
};
use serde_json::Value;

/// Identidade da montagem do laudo do evolutivo; independente da montagem do laudo comparativo.
pub const ASSEMBLY_VERSION: &str = "cost-evolutive:1.0.0";

impl Reportable for Analysis {
    const ASSEMBLY_VERSION: &'static str = ASSEMBLY_VERSION;

    fn adoption_eligible(&self) -> bool {
        self.adoption.adoption_eligible
    }
}

fn refusal(refusal: Refusal) -> &'static str {
    match refusal {
        Refusal::ContractNotQualified => "contrato sem qualificação executável",
        Refusal::SourcesNotQualified => "fontes de custo e terreno não qualificadas",
        Refusal::PendingPremises => "premissa material pendente",
        Refusal::LandMismatch => "terreno incompatível com o avaliando",
        Refusal::LandDateNotReconciled => "data-base do terreno não conciliada com a do caso",
        Refusal::LandNotDocumented => "terreno externo sem evidência no caso",
        Refusal::LandUnavailable => "valor do terreno indisponível",
        Refusal::ReeditionRefused => "a reprodução das benfeitorias tem recusa própria",
        Refusal::ReeditionUnavailable => "custo de reedição indisponível",
        Refusal::FactorUnavailable => "fator de comercialização indisponível",
        Refusal::FoundationNotEstablished => "Tabelas 10/11 sem grau candidato",
        Refusal::NonFramingNotReviewed => "não enquadramento sem revisão profissional",
    }
}

fn adoption_refusal(refusal: AdoptionRefusal) -> &'static str {
    match refusal {
        AdoptionRefusal::ContractNotQualified => {
            "contrato do evolutivo sem qualificação executável"
        }
        AdoptionRefusal::NoChoice => "nenhum cenário escolhido",
        AdoptionRefusal::ChosenScenarioRefused => "o cenário escolhido tem recusas próprias",
    }
}

fn nature(nature: FactorNature) -> &'static str {
    match nature {
        FactorNature::Inferred => "inferido de estudo de mercado",
        FactorNature::Justified => "justificado",
        FactorNature::Arbitrated => "arbitrado",
    }
}

fn changed(premise: ChangedPremise) -> &'static str {
    match premise {
        ChangedPremise::Land => "terreno",
        ChangedPremise::Reproduction => "reprodução",
        ChangedPremise::Depreciation => "depreciação",
        ChangedPremise::CommercialFactor => "fator de comercialização",
    }
}

fn topic(topic: Topic) -> &'static str {
    match topic {
        Topic::LandValue => "valor do terreno",
        Topic::ReeditionCost => "custo de reedição",
        Topic::CommercialFactor => "fator de comercialização",
    }
}

fn framing_state(state: FramingState) -> &'static str {
    match state {
        FramingState::Pending => "pendente",
        FramingState::UnsupportedNotApplicable => "item não aplicável sem regra que o sustente",
        FramingState::ExceedsSources => "nível proposto acima do que a fonte sustenta",
        FramingState::NotEnquadradoCandidate => "candidato a não enquadramento",
        FramingState::DeclaredCandidate => "grau candidato declarado",
    }
}

fn level(level: Option<u8>) -> String {
    level.map_or_else(|| "ausente".into(), |level| level.to_string())
}

fn origin(land: &Value) -> String {
    let field = |path: &str| land.pointer(path).and_then(Value::as_str).unwrap_or("indisponível");
    if land["origin"]["kind"] == "internal" {
        format!(
            "decisão adotada no AIMOB em “{}”, selo {}; responsável {}, registro {}; data-base {}",
            field("/origin/decision/appraisalTitle"),
            field("/origin/decision/decisionHash"),
            field("/origin/decision/professionalName"),
            field("/origin/decision/professionalRegistration"),
            field("/origin/decision/baseDate")
        )
    } else {
        format!(
            "laudo externo “{}”, de {}, credencial {}; data-base {}",
            field("/origin/report/title"),
            field("/origin/report/author"),
            field("/origin/report/credential"),
            field("/origin/report/baseDate")
        )
    }
}

fn scenario_summary(body: &mut String, scenario: &ScenarioResult, reference: bool) {
    paragraph(
        body,
        &format!("Cenário {}. Justificativa: {}", scenario.name, scenario.justification),
    );
    paragraph(
        body,
        &format!(
            "Terreno (VT): {}, de {} — {}.",
            money(scenario.land_value.as_ref()),
            scenario.land_designation,
            origin(&scenario.memory["land"])
        ),
    );
    paragraph(
        body,
        &format!(
            "Reedição (CB): {}. Base VT + CB: {}. Conciliação das duas casas: {}.",
            money(scenario.reedition_value.as_ref()),
            money(scenario.base.as_ref()),
            scenario
                .base_rounding_adjustment
                .as_deref()
                .map_or_else(|| "indisponível".into(), pt_br)
        ),
    );
    paragraph(
        body,
        &format!(
            "Fator de comercialização: {} ({}). Valor (VI): {}.",
            scenario.commercial_factor.as_deref().map_or_else(|| "indisponível".into(), pt_br),
            nature(scenario.factor_nature),
            money(scenario.value.as_ref())
        ),
    );
    if !reference {
        paragraph(
            body,
            &format!(
                "Diferença para o primeiro cenário: {}. Premissas alteradas: {}.",
                money(scenario.difference_from_reference.as_ref()),
                list(scenario.changed_premises.iter().map(|item| changed(*item).to_owned()))
            ),
        );
    }
    paragraph(
        body,
        &format!(
            "Recusas: {}. Premissas pendentes: {}.",
            list(scenario.refusals.iter().map(|item| refusal(*item).to_owned())),
            list(scenario.pending_premises.clone())
        ),
    );
}

fn foundation(body: &mut String, scenario: &ScenarioResult) {
    for item in &scenario.foundation.items {
        paragraph(
            body,
            &format!(
                "{} — Tabela 10, item {} ({}): nível proposto {}, sustentado pela fonte {}, pontos {}. {}",
                scenario.name,
                item.item,
                topic(item.topic),
                level(item.proposed_grade),
                level(item.supported_grade),
                level(item.declared_points),
                item.statement
            ),
        );
    }
    let table = &scenario.foundation.table11;
    paragraph(
        body,
        &format!(
            "{} — Tabela 11: {}; grau candidato {}; pontos {}; não enquadramento {}. Grau qualificado indisponível.",
            scenario.name,
            framing_state(table.state),
            grade(table.candidate_grade),
            table.declared_total_points.map_or_else(|| "ausentes".into(), |p| p.to_string()),
            if table.non_framing_reviewed {
                "revisado pelo profissional"
            } else {
                "sem revisão declarada"
            }
        ),
    );
}

/// Confere o envelope e compõe o laudo do evolutivo.
pub fn render(wire: &Value) -> Result<Vec<u8>, EngineError> {
    let analysis: Analysis = open(wire)?;
    let adoption = &analysis.adoption;
    let mut body = String::new();
    heading(&mut body, "Laudo do método evolutivo");
    if adoption.adoption_eligible {
        paragraph(&mut body, "Escolha profissional sem recusas, sobre a revisão selada abaixo.");
    } else {
        paragraph(
            &mut body,
            &format!(
                "Rascunho de evidências: a escolha não é adotável. Recusas: {}. Este arquivo não constitui laudo profissional concluído.",
                list(adoption.refusals.iter().map(|item| adoption_refusal(*item).to_owned()))
            ),
        );
    }

    heading(&mut body, "Identidade e origem");
    identities(&mut body, wire);
    paragraph(&mut body, &format!("Selo da entrada: {}", analysis.input_hash));
    paragraph(
        &mut body,
        &format!(
            "Contrato do evolutivo: urban-cost-evolutive@{} ({}). Data-base: {}.",
            analysis.contract.version, analysis.contract.sha256, analysis.base_date
        ),
    );

    heading(&mut body, "Avaliando");
    facts(&mut body, "Avaliando", &analysis.target);

    heading(&mut body, "Cenários do valor do imóvel");
    paragraph(
        &mut body,
        "VI = (VT + CB) × FC, calculado uma vez e sem arredondamento intermediário. Os cenários são comparados ao primeiro, sem média, probabilidade ou intervalo de confiança.",
    );
    for (index, scenario) in analysis.scenarios.iter().enumerate() {
        scenario_summary(&mut body, scenario, index == 0);
    }

    heading(&mut body, "Fundamentação: Tabelas 10 e 11");
    paragraph(
        &mut body,
        "Os níveis são propostos pelo profissional para o evolutivo, sem herança nem média dos graus do terreno e do custo. A regra dos 15% não é aplicada.",
    );
    for scenario in &analysis.scenarios {
        foundation(&mut body, scenario);
    }

    heading(&mut body, "Escolha e responsabilidade");
    match &adoption.choice {
        None => paragraph(&mut body, "Nenhum cenário foi escolhido."),
        Some(choice) => {
            let name = analysis
                .scenarios
                .iter()
                .find(|scenario| scenario.id == choice.scenario_id)
                .map_or(choice.scenario_id.as_str(), |scenario| scenario.name.as_str());
            paragraph(
                &mut body,
                &format!("Cenário escolhido: {name}. Justificativa: {}", choice.justification),
            );
            paragraph(
                &mut body,
                &format!(
                    "Responsável: {}, registro {}. Valor calculado do cenário: {}.",
                    choice.professional_name,
                    choice.professional_registration,
                    money(adoption.chosen_value.as_ref())
                ),
            );
        }
    }
    paragraph(
        &mut body,
        &format!(
            "Recusas da escolha: {}. Recusas do cenário escolhido: {}.",
            list(adoption.refusals.iter().map(|item| adoption_refusal(*item).to_owned())),
            list(adoption.chosen_scenario_refusals.iter().map(|item| refusal(*item).to_owned()))
        ),
    );

    heading(&mut body, "Memória de cálculo dos cenários");
    for scenario in &analysis.scenarios {
        paragraph(&mut body, &format!("Custo de reedição do cenário {}:", scenario.name));
        let reedition: Reedition = serde_json::from_value(scenario.memory["reedition"].clone())
            .map_err(|_| EngineError::Domain("Memória da reedição fora do contrato.".into()))?;
        reedition_sections(&mut body, &reedition);
        facts(&mut body, &format!("Cenário {}", scenario.name), &scenario.memory);
    }

    heading(&mut body, "Limitações");
    paragraph(
        &mut body,
        "Nenhum valor é atualizado, convertido ou depreciado automaticamente. Alterar premissas exige nova revisão do caso; esta análise permanece reproduzível pela revisão selada.",
    );
    paragraph(
        &mut body,
        "Qualificação do contrato, das fontes e do grau, validação profissional e conformidade normativa integral permanecem pendentes e independentes deste documento.",
    );
    package(&body, "Laudo do evolutivo excede o orçamento documental.")
}
