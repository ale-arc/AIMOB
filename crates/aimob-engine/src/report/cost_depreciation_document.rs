//! Memória de custo de reedição (C2): DOCX determinístico da depreciação de uma revisão selada.
//!
//! Recuperado de `aimob-privado@85cf6cf5` (`report/cost_depreciation_document.rs`), sem os
//! registros de execução, organização e armazenamento do runtime antigo: a montagem é a revisão
//! selada do caso. Antes de qualquer byte, o custo é refeito a partir da composição e da
//! depreciação transcritas e comparado ao apresentado. O documento é sempre rascunho de
//! evidências: CB calculado não é conclusão profissional.
use super::plain_docx::{facts, heading, package, paragraph};
use super::sealed_analysis::{Reportable, identities, list, open, pt_br};
use crate::{
    EngineError,
    financial::{
        cost::{
            Composition,
            depreciation::{
                CandidateGrade, Depreciation, Detail, FramingState, Reedition, Refusal,
                TreatmentReedition, framing::Topic,
            },
        },
        income::schedule::Amount,
    },
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// Identidade da montagem da memória de reedição.
pub const ASSEMBLY_VERSION: &str = "cost-reedition:1.0.0";

/// O que a memória transcreve: as declarações do caso e o custo que saiu delas.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReeditionMemory {
    pub composition: Composition,
    pub depreciation: Depreciation,
    pub reedition: Reedition,
}

impl Reportable for ReeditionMemory {
    const ASSEMBLY_VERSION: &'static str = ASSEMBLY_VERSION;

    fn adoption_eligible(&self) -> bool {
        self.reedition.adoption_eligible
    }
}

pub(super) fn money(value: Option<&Amount>) -> String {
    value.map_or_else(
        || "indisponível".into(),
        |value| format!("R$ {} (exato: {})", pt_br(&value.display2), pt_br(&value.exact)),
    )
}

pub(super) fn grade(grade: Option<CandidateGrade>) -> &'static str {
    match grade {
        None => "indisponível",
        Some(CandidateGrade::One) => "I",
        Some(CandidateGrade::Two) => "II",
        Some(CandidateGrade::Three) => "III",
    }
}

fn framing_state(state: FramingState) -> &'static str {
    match state {
        FramingState::Pending => "pendente",
        FramingState::UnsupportedNotApplicable => "item não aplicável sem regra que o sustente",
        FramingState::NotEnquadradoCandidate => "candidato a não enquadramento",
        FramingState::DeclaredCandidate => "grau candidato declarado",
    }
}

fn topic(topic: Topic) -> &'static str {
    match topic {
        Topic::DirectCost => "custo direto",
        Topic::BdiIndirects => "BDI e indiretos",
        Topic::Depreciation => "depreciação",
    }
}

fn refusal(refusal: Refusal) -> &'static str {
    match refusal {
        Refusal::ContractNotQualified => "contrato sem qualificação executável",
        Refusal::SourcesNotQualified => "fontes de custo não qualificadas",
        Refusal::ReproductionRefused => "a reprodução tem recusa própria",
        Refusal::PendingPremises => "premissa ou memória pendente",
        Refusal::ReeditionUnavailable => "custo de reedição indisponível",
    }
}

fn treatment(body: &mut String, treatment: &TreatmentReedition) {
    paragraph(
        body,
        &format!(
            "Tratamento {} sobre {}. Reprodução (R): {}. Perda (P): {}. Reedição (CB): {}.",
            treatment.id,
            treatment.component_ids.join(", "),
            money(treatment.reproduction.as_ref()),
            money(treatment.loss.as_ref()),
            money(treatment.reedition.as_ref())
        ),
    );
    match &treatment.detail {
        Detail::DocumentedCoefficient { residual, depreciable_base, loss_rate, .. } => paragraph(
            body,
            &format!(
                "Coeficiente documentado. Residual (VR): {}. Base depreciável (D): {}. Taxa de perda: {}.",
                money(residual.as_ref()),
                money(depreciable_base.as_ref()),
                loss_rate.as_deref().map_or_else(|| "indisponível".into(), pt_br)
            ),
        ),
        Detail::Analytical { recomposition_total, .. } => paragraph(
            body,
            &format!(
                "Via analítica. Recomposições deduzidas: {}. VR, D e taxa não se aplicam e não valem zero.",
                money(recomposition_total.as_ref())
            ),
        ),
    }
}

/// Parcelas, conciliação e Tabelas 6/7 do custo de reedição; compartilhado com o evolutivo.
pub(super) fn reedition_sections(body: &mut String, reedition: &Reedition) {
    for row in &reedition.treatments {
        treatment(body, row);
    }
    paragraph(
        body,
        &format!(
            "Custo de reedição total: {}. Conciliação das duas casas: {}.",
            money(reedition.total.as_ref()),
            reedition.rounding_adjustment.as_deref().map_or_else(|| "indisponível".into(), pt_br)
        ),
    );
    for item in &reedition.foundation.items {
        paragraph(
            body,
            &format!(
                "Tabela 6, item {} ({}): nível proposto {}. {}",
                item.item,
                topic(item.topic),
                item.proposed_grade.map_or_else(|| "ausente".into(), |grade| grade.to_string()),
                item.statement
            ),
        );
    }
    let table = &reedition.foundation.table7;
    paragraph(
        body,
        &format!(
            "Tabela 7: {}; grau candidato {}; pontos {}. Grau qualificado indisponível.",
            framing_state(table.state),
            grade(table.candidate_grade),
            table.declared_total_points.map_or_else(|| "ausentes".into(), |p| p.to_string())
        ),
    );
    paragraph(
        body,
        &format!(
            "Recusas do custo: {}. Premissas pendentes: {}.",
            list(reedition.refusals.iter().map(|item| refusal(*item).to_owned())),
            list(reedition.pending_premises.clone())
        ),
    );
}

/// Confere o envelope, refaz o custo e compõe a memória.
pub fn render(wire: &Value) -> Result<Vec<u8>, EngineError> {
    let memory: ReeditionMemory = open(wire)?;
    if memory.depreciation.reedit(&memory.composition)? != memory.reedition {
        return Err(EngineError::Domain(
            "O custo de reedição apresentado diverge das declarações do caso.".into(),
        ));
    }
    let reedition = &memory.reedition;
    let mut body = String::new();
    heading(&mut body, "Memória de custo de reedição");
    paragraph(
        &mut body,
        &format!(
            "Rascunho de evidências: o custo não é adotável. Recusas: {}. Este arquivo não constitui laudo profissional concluído.",
            list(reedition.refusals.iter().map(|item| refusal(*item).to_owned()))
        ),
    );
    paragraph(
        &mut body,
        "O custo é só das benfeitorias: terreno não entra nem é depreciado. Valores exatos prevalecem sobre a apresentação em duas casas, e ausência não recebe zero.",
    );

    heading(&mut body, "Identidade e origem");
    identities(&mut body, wire);
    paragraph(
        &mut body,
        &format!(
            "Contrato da depreciação: urban-cost-depreciation@{} ({}). Data-base: {}.",
            reedition.contract.version, reedition.contract.sha256, reedition.base_date
        ),
    );

    heading(&mut body, "Reprodução, perda e reedição");
    reedition_sections(&mut body, reedition);

    heading(&mut body, "Depreciação e memória técnica declaradas");
    facts(&mut body, "Depreciação", &json!(memory.depreciation));

    heading(&mut body, "Fontes e composição da reprodução");
    facts(&mut body, "Composição", &json!(memory.composition));

    heading(&mut body, "Memória de cálculo");
    facts(&mut body, "Reedição", &json!(reedition));

    heading(&mut body, "Limitações");
    paragraph(
        &mut body,
        "Nenhuma curva de depreciação é aplicada automaticamente. Níveis e pontos são propostos pelo profissional; qualificação do contrato, das fontes e do grau permanece pendente e independente deste documento.",
    );
    package(&body, "Memória de custo de reedição excede o orçamento documental.")
}
