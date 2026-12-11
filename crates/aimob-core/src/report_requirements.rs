//! Modalidade do laudo e lista dos requisitos obrigatórios derivada do perfil efetivo.
//!
//! A lista nunca é escrita aqui: vem de `reportMinimum` (NBR 14653-1) e de
//! `reportAdditional.full`/`.simplified` (NBR 14653-2) do perfil selado com a execução. Este
//! módulo só guarda o [registro](TOPICS) que liga a chave de cada item do perfil a um assunto do
//! laudo e à verificação do que a montagem transcreve. Item sem verificação conhecida fica
//! pendente com a razão; nunca é dado por atendido. Não renderiza, não decide grau e não
//! substitui o julgamento profissional.

use crate::models::ExecutionMethod;
use crate::{
    CoreError, Result,
    decisions::VerifiedDecision,
    domain::{Document, Subject},
    methods::{GENERAL_NORMATIVE_PROFILE_JSON, URBAN_NORMATIVE_PROFILE_JSON},
    models::FrozenCalculation,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeSet;
use uuid::Uuid;

/// Modalidade escolhida pelo avaliador (NBR 14653-2:2011, 10.1 e 10.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReportModality {
    Full,
    Simplified,
}

impl ReportModality {
    /// Valor de `report_kind` na montagem selada.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Full => "full",
            Self::Simplified => "simplified",
        }
    }
}

/// Estado de um requisito no caso e na decisão escolhida.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RequirementState {
    Met,
    Pending,
    /// A cargo do profissional, fora do software (assinatura): não bloqueia a geração.
    Professional,
}

/// Onde a pendência se resolve, no formato do contrato de prontidão da jornada.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TargetKind {
    /// Campo do documento do caso (`field` é a chave camelCase do documento).
    Field,
    /// Dossiê de um avaliando.
    Subject,
    /// Enquadramento registrado para a execução e o avaliando.
    Framing,
    /// Decisão profissional (nova decisão).
    Decision,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Target {
    pub kind: TargetKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subject_id: Option<Uuid>,
}

impl Target {
    fn field(field: &str) -> Self {
        Self { kind: TargetKind::Field, field: Some(field.into()), subject_id: None }
    }
    fn subject(subject_id: Uuid) -> Self {
        Self { kind: TargetKind::Subject, field: None, subject_id: Some(subject_id) }
    }
    fn of(kind: TargetKind) -> Self {
        Self { kind, field: None, subject_id: None }
    }
}

/// Item do perfil que originou o requisito, com a cláusula lida das fontes do perfil.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClauseRef {
    pub profile_id: String,
    pub reference_id: String,
    pub item_id: String,
    pub key: String,
    pub clause: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Requirement {
    /// Assunto do registro, ou a chave do perfil quando não há verificação implementada.
    pub id: String,
    pub label: String,
    pub references: Vec<ClauseRef>,
    /// Evidência declarada no perfil (`automatic`, `manual`, `automatic_or_manual`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evidence: Option<String>,
    pub state: RequirementState,
    pub reason: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<Target>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileRef {
    pub profile_id: String,
    pub profile_version: String,
    pub profile_hash: String,
    /// Condição de revisão do perfil (`pending_professional_review` enquanto não conferido).
    pub validation_status: String,
}

/// Motivo que impede a modalidade independentemente da lista (por exemplo, Grau III).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Refusal {
    pub clause: String,
    pub reason: String,
    pub target: Target,
}

/// Contrato de prontidão do laudo: a aba Laudo e o painel da jornada leem o mesmo objeto.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Readiness {
    pub modality: ReportModality,
    pub profiles: Vec<ProfileRef>,
    pub requirements: Vec<Requirement>,
    pub refusals: Vec<Refusal>,
    pub can_generate: bool,
}

impl Readiness {
    /// Mensagem da recusa, com cada item pendente e a sua razão.
    pub fn refusal_message(&self) -> String {
        let mut lines: Vec<String> =
            self.refusals.iter().map(|r| format!("{} ({})", r.reason, r.clause)).collect();
        if self.modality == ReportModality::Full {
            lines.extend(
                self.requirements
                    .iter()
                    .filter(|r| r.state == RequirementState::Pending)
                    .map(|r| format!("{}: {}", r.label, r.reason)),
            );
        }
        format!("Geração do laudo recusada. {}", lines.join("; "))
    }
}

/// Perfis efetivos da decisão: o da parte 2 selado com a execução e o da parte 1 que ele herda.
pub struct EffectiveProfiles {
    pub general: Value,
    pub urban: Value,
}

/// Perfis da NBR 14653-1 embutidos, pela versão que o perfil da parte 2 herda.
fn general_profile(version: &str) -> Result<Value> {
    let source = match version {
        "2019.v1" => GENERAL_NORMATIVE_PROFILE_JSON,
        _ => {
            return Err(CoreError::invalid(format!(
                "Perfil NBR 14653-1 {version} herdado pelo perfil efetivo não está disponível."
            )));
        }
    };
    Ok(serde_json::from_str(source)?)
}

fn verified_profile(document: &Value) -> Result<Value> {
    aimob_engine::normative::verify_document(document).map_err(CoreError::integrity)?;
    Ok(document.clone())
}

/// Lê o perfil da parte 2 com que a execução foi selada e o da parte 1 que ele herda.
pub fn effective_profiles(frozen: &FrozenCalculation) -> Result<EffectiveProfiles> {
    let urban = if frozen.execution.method == ExecutionMethod::Factors
        && frozen.input.get("mean_interval_contract").is_some()
    {
        // O IC80 de fatores (#47) lê o perfil que a homogeneização selou no próprio resultado.
        let wire = frozen.recognized.clone().into_wire();
        aimob_engine::normative::resolve_reference(
            &wire["homogenizationEvidence"]["normativeComponents"]["profile"],
            None,
        )
        .map_err(CoreError::integrity)?
    } else if frozen.execution.method == ExecutionMethod::Factors {
        // O pedido de fatores traz a referência do perfil (com o padrão do motor quando omitida)
        // e, se personalizado, o próprio documento.
        let request: aimob_engine::factors::FactorTreatmentRequest =
            serde_json::from_value(frozen.input.clone())?;
        let version = request.profile["profileVersion"].as_str().unwrap_or_default();
        aimob_engine::normative::resolve(request.profile_document.as_ref(), version)
            .map_err(CoreError::integrity)?
    } else {
        match frozen.input.get("profile_document").filter(|d| d.is_object()) {
            Some(document) => verified_profile(document)?,
            // Execuções anteriores ao perfil selado na entrada leem o perfil embutido.
            None => verified_profile(&serde_json::from_str(URBAN_NORMATIVE_PROFILE_JSON)?)?,
        }
    };
    let version = urban["inherits"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|entry| entry["profileId"] == "NBR14653-1")
        .and_then(|entry| entry["profileVersion"].as_str())
        .ok_or_else(|| CoreError::invalid("O perfil efetivo não declara o perfil da parte 1."))?;
    let general = verified_profile(&general_profile(version)?)?;
    Ok(EffectiveProfiles { general, urban })
}

/// Contexto da verificação: o caso, a decisão e a montagem efetivamente selada.
struct Probe<'a> {
    verified: &'a VerifiedDecision,
    subject: Option<&'a Subject>,
    assembly: &'a Value,
}

enum Outcome {
    Met(String),
    Pending(String, Target),
    Professional(String),
}

/// Marcas com que a montagem escreve uma ausência: "(pendência)" no fim do trecho ou uma linha
/// que começa por "Pendência:". Texto livre do avaliador que só cite a palavra não conta.
fn contains_pending(text: &str) -> bool {
    text.contains("(pendência)")
        || text.lines().any(|line| line.trim_start().starts_with("Pendência:"))
}

/// Texto de todos os blocos de uma seção da montagem.
fn section_text(section: &Value) -> String {
    let mut out = Vec::new();
    for block in section["blocks"].as_array().into_iter().flatten() {
        if let Some(text) = block["text"].as_str() {
            out.push(text.to_string());
        }
        for row in
            std::iter::once(&block["header"]).chain(block["rows"].as_array().into_iter().flatten())
        {
            out.extend(
                row.as_array().into_iter().flatten().filter_map(Value::as_str).map(String::from),
            );
        }
    }
    out.join("\n")
}

impl Probe<'_> {
    fn document(&self) -> &Document {
        &self.verified.document
    }

    fn subject_target(&self) -> Target {
        Target::subject(self.verified.decision.subject_id)
    }

    /// Campo do cabeçalho transcrito sem marca de pendência.
    fn header(&self, key: &str, met: &str, missing: &str, target: Target) -> Outcome {
        match self.assembly[key].as_str().map(str::trim) {
            Some(text) if !text.is_empty() && !contains_pending(text) => Outcome::Met(met.into()),
            _ => Outcome::Pending(missing.into(), target),
        }
    }

    /// Seção do laudo transcrita sem marca de pendência.
    fn section(&self, item: &str, missing: &str, target: Target) -> Outcome {
        let section = self.assembly["full_report"]["sections"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|section| section["item"] == item);
        match section {
            None => Outcome::Pending(
                format!("seção 10.1 {item} não transcrita na montagem desta modalidade"),
                target,
            ),
            Some(section) if contains_pending(&section_text(section)) => {
                Outcome::Pending(missing.into(), target)
            }
            Some(_) => Outcome::Met(format!("Seção 10.1 {item} transcrita sem pendência.")),
        }
    }
}

fn requester(p: &Probe) -> Outcome {
    p.header(
        "requester",
        "Solicitante transcrito.",
        "solicitante não informado",
        Target::field("requester"),
    )
}

fn purpose(p: &Probe) -> Outcome {
    p.header(
        "purpose",
        "Finalidade transcrita.",
        "finalidade não informada",
        Target::field("purpose"),
    )
}

fn objective(p: &Probe) -> Outcome {
    p.header(
        "objective",
        "Objetivo transcrito.",
        "objetivo não informado",
        Target::field("objective"),
    )
}

fn assumptions(p: &Probe) -> Outcome {
    let document = p.document();
    let dossier = p.subject.and_then(|s| s.dossier.as_ref());
    let assumptions = dossier.is_some_and(|d| !d.assumptions.trim().is_empty())
        || document.shared_assumptions.as_ref().is_some_and(|s| !s.text.trim().is_empty());
    let limitations = dossier.is_some_and(|d| !d.limitations.trim().is_empty())
        || document.shared_limitations.as_ref().is_some_and(|s| !s.text.trim().is_empty());
    match (assumptions, limitations) {
        (true, true) => Outcome::Met("Pressupostos e condições limitantes registrados.".into()),
        (false, true) => {
            Outcome::Pending("pressupostos não registrados".into(), p.subject_target())
        }
        (true, false) => {
            Outcome::Pending("condições limitantes não registradas".into(), p.subject_target())
        }
        (false, false) => Outcome::Pending(
            "pressupostos e condições limitantes não registrados".into(),
            p.subject_target(),
        ),
    }
}

fn property(p: &Probe) -> Outcome {
    p.header(
        "property_description",
        "Identificação e caracterização do imóvel transcritas.",
        "identificação ou caracterização do imóvel incompleta",
        p.subject_target(),
    )
}

fn market_diagnosis(p: &Probe) -> Outcome {
    p.header(
        "market_diagnosis",
        "Diagnóstico de mercado transcrito.",
        "diagnóstico de mercado não informado para o avaliando",
        Target::field("marketDiagnosis"),
    )
}

fn method(p: &Probe) -> Outcome {
    p.section(
        "g",
        "justificativa da escolha do método e do procedimento não registrada",
        Target::field("methodJustification"),
    )
}

fn specification(p: &Probe) -> Outcome {
    if p.assembly["framing_review"]["document"].is_object() {
        Outcome::Met("Enquadramento profissional registrado na decisão.".into())
    } else {
        Outcome::Pending(
            "enquadramento profissional não registrado para esta decisão".into(),
            Target::of(TargetKind::Framing),
        )
    }
}

fn data_sheet(p: &Probe) -> Outcome {
    p.section("i", "elemento excluído sem justificativa registrada", Target::field("sample"))
}

fn variables(p: &Probe) -> Outcome {
    p.section(
        "j",
        "variável qualitativa sem escala, código ou critério de enquadramento",
        Target::field("variables"),
    )
}

fn memory(p: &Probe) -> Outcome {
    p.section(
        "k",
        "manifestação de coerência do modelo não registrada para esta execução",
        Target::field("modelCoherence"),
    )
}

fn result(p: &Probe) -> Outcome {
    p.section(
        "l",
        "categoria de Y (unitário ou total) ou variável-base do avaliando não declarada",
        Target::field("dependentCategory"),
    )
}

fn signature(_: &Probe) -> Outcome {
    external_signature()
}

fn external_signature() -> Outcome {
    Outcome::Professional(
        "Qualificação e assinatura do responsável técnico, apostas fora do software.".into(),
    )
}

fn place_date(p: &Probe) -> Outcome {
    p.section(
        "m",
        "cidade de elaboração não registrada no perfil local ou na decisão",
        Target::of(TargetKind::Decision),
    )
}

fn documents(p: &Probe) -> Outcome {
    let documented = p.subject.and_then(|s| s.dossier.as_ref()).is_some_and(|d| {
        !d.characterization.documentary_description.trim().is_empty()
            || !d.characterization.registration.trim().is_empty()
    });
    if documented {
        Outcome::Met("Documentação do imóvel registrada no dossiê.".into())
    } else {
        Outcome::Pending(
            "documentação utilizada não registrada no dossiê do avaliando".into(),
            p.subject_target(),
        )
    }
}

fn additional(_: &Probe) -> Outcome {
    Outcome::Met("Requisitos da NBR 14653-2 derivados do perfil nesta mesma lista.".into())
}

/// Entrada do registro: o assunto do laudo, as chaves que o perfil usa em cada parte e a
/// verificação. Itens da parte 1 e da parte 2 sobre o mesmo assunto aparecem uma vez; a
/// correspondência entre a numeração de 2001 citada pela parte 2 e a de 2019 é por assunto.
struct Topic {
    id: &'static str,
    label: &'static str,
    part1: Option<&'static str>,
    part2: Option<&'static str>,
    /// Alínea de 10.1 da seção da montagem que transcreve o assunto.
    section: Option<&'static str>,
    check: fn(&Probe) -> Outcome,
}

/// Registro único entre as chaves do perfil e a montagem do laudo.
const TOPICS: &[Topic] = &[
    Topic {
        id: "requester",
        label: "Identificação do solicitante",
        part1: Some("requester"),
        part2: Some("requester"),
        section: None,
        check: requester,
    },
    Topic {
        id: "purpose",
        label: "Finalidade",
        part1: Some("purpose"),
        part2: Some("purpose"),
        section: None,
        check: purpose,
    },
    Topic {
        id: "objective",
        label: "Objetivo",
        part1: Some("objective"),
        part2: Some("objective"),
        section: None,
        check: objective,
    },
    Topic {
        id: "assumptions_limiting_conditions",
        label: "Pressupostos, ressalvas e condições limitantes",
        part1: Some("assumptions_limiting_conditions"),
        part2: Some("assumptions_limiting_conditions"),
        section: None,
        check: assumptions,
    },
    Topic {
        id: "property_identification_characterization",
        label: "Identificação e caracterização do imóvel",
        part1: Some("property_identification_characterization"),
        part2: Some("property_identification_characterization"),
        section: None,
        check: property,
    },
    Topic {
        id: "market_diagnosis",
        label: "Diagnóstico de mercado",
        part1: None,
        part2: Some("market_diagnosis"),
        section: None,
        check: market_diagnosis,
    },
    Topic {
        id: "method_procedure",
        label: "Método, procedimento e justificativa da escolha",
        part1: Some("method_and_choice_justification"),
        part2: Some("method_procedure"),
        section: Some("g"),
        check: method,
    },
    Topic {
        id: "specification",
        label: "Especificação da avaliação",
        part1: Some("specification"),
        part2: Some("specification_and_requested_score"),
        section: Some("h"),
        check: specification,
    },
    Topic {
        id: "market_data_table",
        label: "Planilha dos dados utilizados",
        part1: Some("effective_data_information"),
        part2: Some("market_data_table"),
        section: Some("i"),
        check: data_sheet,
    },
    Topic {
        id: "variables",
        label: "Variáveis, critérios e escalas",
        part1: None,
        part2: Some("variables_qualitative_criteria_scales"),
        section: Some("j"),
        check: variables,
    },
    Topic {
        id: "calculation_memory",
        label: "Tratamento dos dados e memória de cálculo",
        part1: Some("calculation_memory"),
        part2: Some(
            "treatment_calculation_memory_arbitration_justification_observed_estimated_chart",
        ),
        section: Some("k"),
        check: memory,
    },
    Topic {
        id: "result_reference_date",
        label: "Resultado e data de referência",
        part1: Some("result_reference_date"),
        part2: Some("result_reference_date"),
        section: Some("l"),
        check: result,
    },
    Topic {
        id: "professional_signature",
        label: "Qualificação e assinatura do responsável técnico",
        part1: Some("professional_qualification_signature"),
        part2: Some("professional_qualification_manual_signature"),
        section: Some("m"),
        check: signature,
    },
    Topic {
        id: "place_date",
        label: "Local e data do laudo",
        part1: Some("place_date"),
        part2: None,
        section: Some("m"),
        check: place_date,
    },
    Topic {
        id: "documents_used",
        label: "Documentação utilizada",
        part1: Some("documents_used"),
        part2: None,
        section: None,
        check: documents,
    },
    Topic {
        id: "additional_part_requirements",
        label: "Requisitos da parte específica",
        part1: Some("additional_part_requirements"),
        part2: None,
        section: None,
        check: additional,
    },
];

/// Requisito derivado do perfil, antes de ser verificado no caso.
#[derive(Debug)]
pub struct Derived {
    topic: Option<&'static Topic>,
    key: String,
    references: Vec<ClauseRef>,
    evidence: Option<String>,
    external: bool,
}

impl std::fmt::Debug for Topic {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.id)
    }
}

fn clause(profile: &Value, reference_id: &str, item: Option<&str>) -> String {
    let section = profile["references"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|r| r["id"] == reference_id)
        .and_then(|r| r["section"].as_str())
        .unwrap_or(reference_id);
    let label = profile["label"].as_str().unwrap_or_default().trim_start_matches("ABNT ");
    match item {
        Some(item) => format!("{label}, {section} {item}"),
        None => format!("{label}, {section}"),
    }
}

fn reference(
    profile: &Value,
    reference_id: &str,
    item_id: &str,
    key: &str,
    letter: bool,
) -> ClauseRef {
    ClauseRef {
        profile_id: profile["profileId"].as_str().unwrap_or_default().into(),
        reference_id: reference_id.into(),
        item_id: item_id.into(),
        key: key.into(),
        clause: clause(profile, reference_id, letter.then_some(item_id)),
    }
}

fn missing(what: &str) -> CoreError {
    CoreError::invalid(format!("O perfil efetivo não declara {what}."))
}

/// Lista dos requisitos da modalidade, lida dos perfis, na ordem de 10.1 e depois os da parte 1.
///
/// No simplificado, 10.2 define quais assuntos de 10.1 o laudo traz: o item da parte 1 cujo
/// assunto é uma alínea de 10.1 fora de 10.2 não entra; os assuntos só da parte 1 continuam.
pub fn derive(profiles: &EffectiveProfiles, modality: ReportModality) -> Result<Vec<Derived>> {
    let (general, urban) = (&profiles.general, &profiles.urban);
    let minimum = &general["rules"]["reportMinimum"];
    let minimum_ref = minimum["referenceId"]
        .as_str()
        .ok_or_else(|| missing("o conteúdo mínimo do laudo (parte 1)"))?;
    let minimum_items = minimum["items"]
        .as_array()
        .ok_or_else(|| missing("o conteúdo mínimo do laudo (parte 1)"))?;
    let full = &urban["rules"]["reportAdditional"]["full"];
    let full_ref =
        full["referenceId"].as_str().ok_or_else(|| missing("o conteúdo do laudo completo"))?;
    let full_items =
        full["items"].as_array().ok_or_else(|| missing("o conteúdo do laudo completo"))?;
    let (modality_ref, chosen): (&str, BTreeSet<String>) = match modality {
        ReportModality::Full => (
            full_ref,
            full_items.iter().filter_map(|i| i["id"].as_str().map(String::from)).collect(),
        ),
        ReportModality::Simplified => {
            let simplified = &urban["rules"]["reportAdditional"]["simplified"];
            (
                simplified["referenceId"]
                    .as_str()
                    .ok_or_else(|| missing("o laudo simplificado"))?,
                simplified["requiredFullItemIds"]
                    .as_array()
                    .ok_or_else(|| missing("o laudo simplificado"))?
                    .iter()
                    .filter_map(|i| i.as_str().map(String::from))
                    .collect(),
            )
        }
    };

    let mut excluded = BTreeSet::new();
    let mut list: Vec<Derived> = Vec::new();
    for item in full_items {
        let (Some(letter), Some(key)) = (item["id"].as_str(), item["key"].as_str()) else {
            return Err(missing("a chave de um item do laudo completo"));
        };
        if !chosen.contains(letter) {
            excluded.insert(key.to_string());
            continue;
        }
        let mut reference = reference(urban, full_ref, letter, key, true);
        if modality_ref != full_ref {
            reference.clause =
                format!("{} (por {})", reference.clause, clause(urban, modality_ref, None));
        }
        list.push(Derived {
            topic: TOPICS.iter().find(|t| t.part2 == Some(key)),
            key: key.into(),
            references: vec![reference],
            evidence: None,
            external: false,
        });
    }
    for item in minimum_items {
        let id =
            item["id"].as_str().ok_or_else(|| missing("a chave de um item do conteúdo mínimo"))?;
        let topic = TOPICS.iter().find(|t| t.part1 == Some(id));
        if topic.and_then(|t| t.part2).is_some_and(|key| excluded.contains(key)) {
            continue;
        }
        let reference = reference(general, minimum_ref, id, id, false);
        let evidence = item["evidence"].as_str().map(String::from);
        let external = item["externalSigning"].as_bool().unwrap_or(false);
        match list
            .iter_mut()
            .find(|d| topic.is_some() && d.topic.map(|t| t.id) == topic.map(|t| t.id))
        {
            Some(existing) => {
                existing.references.insert(0, reference);
                existing.evidence = evidence.or(existing.evidence.take());
                existing.external |= external;
            }
            None => list.push(Derived {
                topic,
                key: id.into(),
                references: vec![reference],
                evidence,
                external,
            }),
        }
    }
    Ok(list)
}

/// Alíneas de 10.1 cujas seções a montagem desta lista transcreve.
pub fn sections(list: &[Derived]) -> BTreeSet<&'static str> {
    list.iter().filter_map(|d| d.topic.and_then(|t| t.section)).collect()
}

/// Seção de abertura do simplificado: declara a modalidade e as alíneas que o laudo traz.
pub fn simplified_statement(profiles: &EffectiveProfiles, list: &[Derived]) -> Value {
    let urban = &profiles.urban;
    let simplified = urban["rules"]["reportAdditional"]["simplified"]["referenceId"]
        .as_str()
        .unwrap_or_default();
    let full =
        urban["rules"]["reportAdditional"]["full"]["referenceId"].as_str().unwrap_or_default();
    let letters: Vec<&str> = list
        .iter()
        .flat_map(|d| &d.references)
        .filter(|r| r.reference_id == full)
        .map(|r| r.item_id.as_str())
        .collect();
    let general =
        profiles.general["rules"]["reportMinimum"]["referenceId"].as_str().unwrap_or_default();
    let text = format!(
        "Laudo de avaliação simplificado ({}): apresenta de forma resumida as alíneas {} de {} e, do conteúdo mínimo de {}, os itens sem correspondente em 10.1. Modalidade escolhida pelo responsável técnico; não substitui o laudo completo.",
        clause(urban, simplified, None),
        letters.join(", "),
        clause(urban, full, None),
        clause(&profiles.general, general, None),
    );
    serde_json::json!({
        "item": "modalidade",
        "title": format!("Modalidade do laudo ({})", clause(urban, simplified, None)),
        "blocks": [{"kind": "paragraph", "text": text}],
    })
}

fn profile_ref(profile: &Value) -> ProfileRef {
    let text = |key: &str| profile[key].as_str().unwrap_or_default().to_string();
    ProfileRef {
        profile_id: text("profileId"),
        profile_version: text("profileVersion"),
        profile_hash: text("profileHash"),
        validation_status: profile["validation"]["validationStatus"]
            .as_str()
            .unwrap_or("unknown")
            .into(),
    }
}

/// Grau III registrado na decisão impede o simplificado quando o perfil o exige (9.2.1.1 a,
/// 9.2.2.1 a): a regra vem dos requisitos adicionais do grau no perfil, não deste código.
fn grade_refusals(verified: &VerifiedDecision, urban: &Value) -> Vec<Refusal> {
    let framing = &verified.decision.document["framingReview"]["document"]["framing"];
    let Some(grade) = framing["final_grade"].as_str() else {
        return Vec::new();
    };
    let table = if verified.frozen.execution.method == ExecutionMethod::Factors {
        &urban["rules"]["factorTreatment"]["foundation"]["table4"]
    } else {
        &urban["rules"]["foundation"]["table2"]
    };
    let rule = &table["grades"][grade]["additionalRequirements"];
    let requires_full = rule["items"]
        .as_array()
        .is_some_and(|items| items.iter().any(|item| item == "full_report_modality"));
    if !requires_full {
        return Vec::new();
    }
    let reference_id = rule["referenceId"].as_str().unwrap_or_default();
    vec![Refusal {
        clause: format!("{} a", clause(urban, reference_id, None)),
        reason: format!(
            "O enquadramento registrado na decisão é Grau {grade}, que exige laudo na modalidade completa; o grau registrado não é alterado"
        ),
        target: Target::of(TargetKind::Decision),
    }]
}

/// Verifica cada requisito no caso, na decisão e na montagem selada desta modalidade.
pub fn assess(
    profiles: &EffectiveProfiles,
    modality: ReportModality,
    list: Vec<Derived>,
    verified: &VerifiedDecision,
    assembly: &Value,
) -> Readiness {
    let probe = Probe {
        verified,
        subject: verified.document.subjects.iter().find(|s| s.id == verified.decision.subject_id),
        assembly,
    };
    let requirements: Vec<Requirement> = list
        .into_iter()
        .map(|derived| {
            let (state, reason, target) = judge(&derived, |topic| (topic.check)(&probe));
            Requirement {
                id: derived.topic.map_or(derived.key.clone(), |t| t.id.to_string()),
                label: derived.topic.map_or(derived.key, |t| t.label.to_string()),
                references: derived.references,
                evidence: derived.evidence,
                state,
                reason,
                target,
            }
        })
        .collect();
    let refusals = match modality {
        ReportModality::Simplified => grade_refusals(verified, &profiles.urban),
        ReportModality::Full => Vec::new(),
    };
    let can_generate = refusals.is_empty()
        && (modality == ReportModality::Simplified
            || requirements.iter().all(|r| r.state != RequirementState::Pending));
    Readiness {
        modality,
        profiles: vec![profile_ref(&profiles.general), profile_ref(&profiles.urban)],
        requirements,
        refusals,
        can_generate,
    }
}

/// Estado de um requisito: sem verificação conhecida fica pendente; assinatura externa fica a
/// cargo do profissional; os demais seguem a verificação do registro.
fn judge(
    derived: &Derived,
    check: impl FnOnce(&Topic) -> Outcome,
) -> (RequirementState, String, Option<Target>) {
    let outcome = match derived.topic {
        None => {
            return (RequirementState::Pending, "sem verificação implementada".into(), None);
        }
        Some(_) if derived.external => external_signature(),
        Some(topic) => check(topic),
    };
    match outcome {
        Outcome::Met(reason) => (RequirementState::Met, reason, None),
        Outcome::Pending(reason, target) => (RequirementState::Pending, reason, Some(target)),
        Outcome::Professional(reason) => (RequirementState::Professional, reason, None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn official() -> EffectiveProfiles {
        EffectiveProfiles {
            general: general_profile("2019.v1").expect("parte 1"),
            urban: serde_json::from_str(URBAN_NORMATIVE_PROFILE_JSON).expect("parte 2"),
        }
    }

    fn ids(list: &[Derived]) -> Vec<&str> {
        list.iter().map(|d| d.topic.map_or(d.key.as_str(), |t| t.id)).collect()
    }

    #[test]
    fn completo_une_as_partes_por_assunto_na_ordem_de_10_1() {
        let list = derive(&official(), ReportModality::Full).expect("lista");
        assert_eq!(
            ids(&list),
            [
                "requester",
                "purpose",
                "objective",
                "assumptions_limiting_conditions",
                "property_identification_characterization",
                "market_diagnosis",
                "method_procedure",
                "specification",
                "market_data_table",
                "variables",
                "calculation_memory",
                "result_reference_date",
                "professional_signature",
                "documents_used",
                "place_date",
                "additional_part_requirements",
            ]
        );
        let method = &list[6];
        assert_eq!(
            method.references.iter().map(|r| r.clause.as_str()).collect::<Vec<_>>(),
            ["NBR 14653-1:2019, 9", "NBR 14653-2:2011, 10.1 g"]
        );
        assert_eq!(method.evidence.as_deref(), Some("manual"));
        assert!(list[12].external, "assinatura declarada como externa na parte 1");
        assert_eq!(
            sections(&list).into_iter().collect::<Vec<_>>(),
            ["g", "h", "i", "j", "k", "l", "m"]
        );
    }

    #[test]
    fn simplificado_traz_so_as_alineas_de_10_2_e_os_assuntos_proprios_da_parte_1() {
        let list = derive(&official(), ReportModality::Simplified).expect("lista");
        let ids = ids(&list);
        for absent in
            ["market_data_table", "variables", "result_reference_date", "professional_signature"]
        {
            assert!(!ids.contains(&absent), "{absent}");
        }
        for present in ["calculation_memory", "specification", "documents_used", "place_date"] {
            assert!(ids.contains(&present), "{present}");
        }
        assert_eq!(
            list[0].references[1].clause,
            "NBR 14653-2:2011, 10.1 a (por NBR 14653-2:2011, 10.2)"
        );
        assert_eq!(sections(&list).into_iter().collect::<Vec<_>>(), ["g", "h", "k", "m"]);
    }

    #[test]
    fn trocar_o_perfil_muda_a_lista_e_item_desconhecido_fica_pendente() {
        let mut profiles = official();
        let items = profiles.urban["rules"]["reportAdditional"]["full"]["items"]
            .as_array_mut()
            .expect("itens");
        items.retain(|item| item["id"] != "f");
        items.push(json!({"id": "n", "key": "registro_fotografico"}));
        let list = derive(&profiles, ReportModality::Full).expect("lista");
        let ids = ids(&list);
        assert!(!ids.contains(&"market_diagnosis"));
        let unknown = list.iter().find(|d| d.key == "registro_fotografico").expect("novo item");
        assert!(unknown.topic.is_none());
        assert_eq!(unknown.references[0].clause, "NBR 14653-2:2011, 10.1 n");
        let (state, reason, target) =
            judge(unknown, |_| unreachable!("sem verificação, nada é verificado"));
        assert_eq!(state, RequirementState::Pending);
        assert_eq!(reason, "sem verificação implementada");
        assert!(target.is_none());
    }

    #[test]
    fn so_a_marca_da_montagem_conta_como_pendencia() {
        assert!(contains_pending("Justificativa: não registrada (pendência)."));
        assert!(contains_pending("Endereço: x\nPendência: caracterização não informada."));
        assert!(!contains_pending("Mercado sem pendência documental; dados homogêneos."));
    }

    #[test]
    fn assinatura_externa_nao_bloqueia_e_perfil_sem_requisitos_e_recusado() {
        let list = derive(&official(), ReportModality::Full).expect("lista");
        let signature = list.iter().find(|d| d.external).expect("assinatura");
        let (state, _, _) = judge(signature, |_| unreachable!("assinatura não é verificada"));
        assert_eq!(state, RequirementState::Professional);

        let mut profiles = official();
        profiles.urban["rules"].as_object_mut().expect("regras").remove("reportAdditional");
        assert!(derive(&profiles, ReportModality::Full).is_err());
    }
}
