//! Canonical report assembly and deterministic native DOCX generation via `aimob-engine`.

use crate::models::ExecutionMethod;
use crate::{
    CoreError, Result,
    decisions::VerifiedDecision,
    domain::Document,
    dossier,
    inspection::{Inspection, InspectionStatus, ScopeKind},
    paradigm::ParadigmSituation,
    report_content, report_factor_conclusion, report_inference,
    report_requirements::{self, Readiness, ReportModality},
    version::APP_VERSION,
};
use aimob_engine::{
    canonical::canonical_hash,
    report::{parse_report_assembly, render_docx, render_pdf, validate_docx_invariants},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use uuid::Uuid;

pub const DOCX_EXTENSION: &str = "docx";
pub const DOCX_MEDIA_TYPE: &str =
    "application/vnd.openxmlformats-officedocument.wordprocessingml.document";

fn text_or_pending(value: &str) -> &str {
    if value.trim().is_empty() { "não informado (pendência)" } else { value }
}

fn capitalized(value: &str) -> String {
    let mut chars = value.chars();
    chars.next().map(|first| first.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

/// Report wording of who inspected, relative to the report's responsible technician.
fn inspector_clause(inspection: &Inspection, technician: &str) -> String {
    match &inspection.inspector {
        Some(inspector) if inspector.responsible_technician => {
            format!(" pelo responsável técnico do laudo, {}", text_or_pending(technician))
        }
        Some(inspector) => format!(
            " por {}, vistoriador distinto do responsável técnico do laudo, {}",
            inspector.identification(),
            text_or_pending(technician)
        ),
        None => format!(" por {}", inspection.responsible),
    }
}

/// Report wording that distinguishes full, partial and not-performed inspections.
pub(crate) fn inspection_statement(inspection: &Inspection, technician: &str) -> String {
    if inspection.status == InspectionStatus::NotPerformed {
        return format!(
            "Vistoria não realizada. Responsável pelo registro: {}. Motivo: {}. Limitações: {}",
            inspection.responsible, inspection.reason, inspection.limitations
        );
    }
    let date = inspection.performed_at.as_deref().unwrap_or("não informado");
    let by = inspector_clause(inspection, technician);
    let limitations = text_or_pending(&inspection.limitations);
    match &inspection.scope {
        None => format!("Vistoria realizada em {date}{by}. Limitações: {limitations}"),
        Some(scope) if scope.kind == ScopeKind::Full => {
            format!("Vistoria completa realizada em {date}{by}. Limitações: {limitations}")
        }
        Some(scope) => format!(
            "Vistoria parcial realizada em {date}{by}, com acesso por: {}. Justificativa da falta de acesso interno: {}. Fontes alternativas: {}. Limitações: {limitations}",
            scope.access.iter().map(|a| a.label()).collect::<Vec<_>>().join(", "),
            scope.interior_justification,
            scope.alternative_sources
        ),
    }
}

/// Report wording that names the declared paradigm situation and the client agreement.
pub(crate) fn paradigm_statement(paradigm: &ParadigmSituation, document: &Document) -> String {
    let mut text = format!(
        "Situação paradigma {} declarada. Justificativa: {}",
        paradigm.kind.label(),
        paradigm.justification.trim()
    );
    if !paradigm.hypotheses.is_empty() {
        let hypotheses = paradigm
            .hypotheses
            .iter()
            .map(|h| {
                let label = document
                    .variables
                    .iter()
                    .find(|v| v.key == h.variable_key)
                    .map_or(h.variable_key.as_str(), |v| v.label.as_str());
                format!("{label}: {}", h.hypothesis.trim())
            })
            .collect::<Vec<_>>()
            .join("; ");
        text.push_str(&format!("\nHipóteses: {hypotheses}"));
    }
    match &paradigm.agreement {
        Some(a) => text.push_str(&format!(
            "\nAcordo com o contratante: {} em {}. Termos: {}",
            a.party.trim(),
            a.agreed_at,
            a.terms.trim()
        )),
        None => text.push_str("\nAcordo com o contratante não registrado (pendência)."),
    }
    text
}

/// Formats a normalized decimal string using Portuguese thousand/decimal separators.
pub fn format_decimal(value: &str) -> String {
    let (whole, fraction) = value.split_once('.').unwrap_or((value, ""));
    let mut grouped = String::new();
    for (index, ch) in whole.chars().rev().enumerate() {
        if index > 0 && index % 3 == 0 {
            grouped.push('.');
        }
        grouped.push(ch);
    }
    let whole = grouped.chars().rev().collect::<String>();
    let fraction = if fraction.len() < 2 { format!("{fraction:0<2}") } else { fraction.into() };
    format!("{whole},{fraction}")
}

/// Versão da montagem gravada no conteúdo selado. A 1 não tinha marcador nem seções do laudo
/// completo; a 2 não tinha a memória do suporte multivariado; a 3 não tinha modalidade; a 4 não
/// trazia o estimando nem os requisitos de revisão da inferência; a 5 não trazia as anotações
/// profissionais do suporte; a 6 não trazia a versão do AIMOB que gerou o laudo nem a do motor da
/// execução; a 7 não trazia a conclusão do tratamento por fatores (#47); a 8 não trazia a
/// pendência da retransformação (#37); a 9 não trazia a pertença ao envoltório sem margem (#38).
/// Todas continuam reconstruíveis para verificar os laudos gerados antes da 10.
pub const ASSEMBLY_VERSION: u32 = 10;

fn sealed(assembly: &Value) -> Result<String> {
    canonical_hash(assembly).map_err(|_| CoreError::invalid("Montagem documental inválida."))
}

/// Montagem selada de uma modalidade e a prontidão dos requisitos verificada sobre ela.
pub struct PreparedReport {
    pub assembly: Value,
    pub hash: String,
    pub readiness: Readiness,
    /// Versão do AIMOB selada na montagem: quem grava o laudo grava esta, para a verificação.
    pub app_version: &'static str,
}

/// Memória do suporte multivariado do avaliando (#676), repassada da execução congelada sem
/// recálculo: grava `support_memory` e põe o bloco `support` ao fim da seção 10.1 k.
fn attach_support(verified: &VerifiedDecision, assembly: &mut Value) -> Result<()> {
    let subject = verified.decision.subject_id;
    let Some(support) = crate::support::subject_support(&verified.frozen.execution, subject) else {
        return Ok(());
    };
    assembly["support_memory"] = support.clone();
    memory_blocks(assembly)?.push(json!({"kind": "support"}));
    Ok(())
}

/// Blocos da memória de cálculo (10.1 k) da montagem.
fn memory_blocks(assembly: &mut Value) -> Result<&mut Vec<Value>> {
    assembly["full_report"]["sections"]
        .as_array_mut()
        .and_then(|sections| {
            sections.iter_mut().find(|s| s["title"] == report_content::MEMORY_SECTION_TITLE)
        })
        .and_then(|section| section["blocks"].as_array_mut())
        .ok_or_else(|| CoreError::invalid("Montagem documental sem memória de cálculo."))
}

/// Monta o laudo da modalidade e verifica a lista de requisitos derivada do perfil efetivo sobre o
/// que a montagem transcreve. Não grava nada e não recusa: quem gera decide. A versão do AIMOB
/// selada é a deste binário, que é quem gera.
pub fn prepare(
    verified: &VerifiedDecision,
    report_id: Uuid,
    prepared_at: &str,
    modality: ReportModality,
) -> Result<PreparedReport> {
    let profiles = report_requirements::effective_profiles(&verified.frozen)?;
    let list = report_requirements::derive(&profiles, modality)?;
    let assembly =
        assembly_v10(verified, report_id, prepared_at, modality, &profiles, &list, APP_VERSION)?;
    let hash = sealed(&assembly)?;
    let readiness = report_requirements::assess(&profiles, modality, list, verified, &assembly);
    Ok(PreparedReport { assembly, hash, readiness, app_version: APP_VERSION })
}

/// Montagem de uma modalidade, a partir do perfil efetivo e da lista de requisitos derivada dele.
type ModalBuilder = fn(
    &VerifiedDecision,
    Uuid,
    &str,
    ReportModality,
    &report_requirements::EffectiveProfiles,
    &[report_requirements::Derived],
) -> Result<Value>;

/// Montagem que sela também a versão do AIMOB que gerou o laudo.
type VersionedBuilder = fn(
    &VerifiedDecision,
    Uuid,
    &str,
    ReportModality,
    &report_requirements::EffectiveProfiles,
    &[report_requirements::Derived],
    &str,
) -> Result<Value>;

/// Montagens com a versão do AIMOB, da atual para a mais antiga.
const VERSIONED_ASSEMBLIES: [(u32, VersionedBuilder); 4] =
    [(ASSEMBLY_VERSION, assembly_v10), (9, assembly_v9), (8, assembly_v8), (7, assembly_v7)];

/// Montagens congeladas com modalidade, da mais nova para a mais antiga, como a verificação as
/// tenta depois das que selam a versão do AIMOB.
const MODAL_ASSEMBLIES: [(u32, ModalBuilder); 3] =
    [(6, assembly_v6), (5, assembly_v5), (4, assembly_v4)];

/// Montagem 10 (atual): a 9 em que a memória do suporte pode trazer a pertença ao envoltório por
/// programação linear, com a margem nula e o motivo (`multivariate_support/1.1.0`). A memória é
/// transcrita da execução congelada: sobre uma execução 1.0.0, difere da 9 só pelo número.
fn assembly_v10(
    verified: &VerifiedDecision,
    report_id: Uuid,
    prepared_at: &str,
    modality: ReportModality,
    profiles: &report_requirements::EffectiveProfiles,
    list: &[report_requirements::Derived],
    app_version: &str,
) -> Result<Value> {
    let mut assembly =
        assembly_v9(verified, report_id, prepared_at, modality, profiles, list, app_version)?;
    assembly["assembly_version"] = json!(10);
    Ok(assembly)
}

/// Montagem 9, congelada: a 8 com a pendência da retransformação sob heterocedasticidade (ADR 0024)
/// entre as limitações, quando a execução a publica (`y-retransformation/1.1.0`). A memória do
/// estimando transcreve o smearing de Duan pelas linhas da execução, como os outros estimadores.
fn assembly_v9(
    verified: &VerifiedDecision,
    report_id: Uuid,
    prepared_at: &str,
    modality: ReportModality,
    profiles: &report_requirements::EffectiveProfiles,
    list: &[report_requirements::Derived],
    app_version: &str,
) -> Result<Value> {
    let mut assembly =
        assembly_v8(verified, report_id, prepared_at, modality, profiles, list, app_version)?;
    assembly["assembly_version"] = json!(9);
    append_limitations(&mut assembly, &report_inference::pending_limitations(verified));
    Ok(assembly)
}

/// Acrescenta linhas às limitações da montagem, uma por linha; sem linhas, nada muda.
fn append_limitations(assembly: &mut Value, lines: &[String]) {
    if !lines.is_empty() {
        let text = assembly["limitations"].as_str().unwrap_or_default().to_owned();
        assembly["limitations"] = json!(format!("{text}\n{}", lines.join("\n")));
    }
}

/// Montagem 8, congelada: a 7 com a conclusão do tratamento por fatores (#47) ao fim da memória de
/// cálculo e a cobertura condicional entre as limitações. Fora de fatores, igual à 7. O julgamento
/// profissional dos itens 1 e 3 (#59) só aparece quando a decisão o traz, o que nenhuma decisão de
/// fatores anterior a ele podia: os laudos v8 já gerados continuam com o mesmo conteúdo.
fn assembly_v8(
    verified: &VerifiedDecision,
    report_id: Uuid,
    prepared_at: &str,
    modality: ReportModality,
    profiles: &report_requirements::EffectiveProfiles,
    list: &[report_requirements::Derived],
    app_version: &str,
) -> Result<Value> {
    let mut assembly =
        assembly_v7(verified, report_id, prepared_at, modality, profiles, list, app_version)?;
    assembly["assembly_version"] = json!(8);
    if report_requirements::sections(list).contains("k") {
        let blocks = report_factor_conclusion::blocks(verified)?;
        memory_blocks(&mut assembly)?.extend(blocks);
    }
    append_limitations(&mut assembly, &report_factor_conclusion::limitations(verified)?);
    Ok(assembly)
}

/// Montagem 7, congelada: a 6 com o rodapé técnico de versões (#778). `app_version` é a versão do
/// AIMOB que gerou o laudo, recebida de quem monta (na geração, a deste binário; na verificação, a
/// gravada com o laudo). `engine_version` vem da execução congelada que sustenta a decisão, não do
/// binário que monta.
fn assembly_v7(
    verified: &VerifiedDecision,
    report_id: Uuid,
    prepared_at: &str,
    modality: ReportModality,
    profiles: &report_requirements::EffectiveProfiles,
    list: &[report_requirements::Derived],
    app_version: &str,
) -> Result<Value> {
    let mut assembly = assembly_v6(verified, report_id, prepared_at, modality, profiles, list)?;
    assembly["assembly_version"] = json!(7);
    assembly["app_version"] = json!(app_version);
    assembly["engine_version"] = json!(verified.frozen.execution.engine_version);
    Ok(assembly)
}

/// Montagem 6, congelada: a 5 com as anotações profissionais do suporte (#752) que o documento
/// congelado da decisão ancora na execução dela, ao lado da memória do suporte. Mudar o conteúdo
/// aqui invalida o selo dos laudos v6.
fn assembly_v6(
    verified: &VerifiedDecision,
    report_id: Uuid,
    prepared_at: &str,
    modality: ReportModality,
    profiles: &report_requirements::EffectiveProfiles,
    list: &[report_requirements::Derived],
) -> Result<Value> {
    let mut assembly = assembly_v5(verified, report_id, prepared_at, modality, profiles, list)?;
    assembly["assembly_version"] = json!(6);
    if assembly.get("support_memory").is_some() {
        let notes = crate::support::report_notes(
            &verified.document,
            &verified.frozen.execution,
            verified.decision.subject_id,
        );
        if !notes.is_empty() {
            assembly["support_notes"] = json!(notes);
        }
    }
    Ok(assembly)
}

/// Montagem 5, congelada: a 4 com a memória do estimando e os requisitos de revisão da
/// inferência ao fim da memória de cálculo (10.1 k). Mudar o conteúdo aqui invalida o selo dos
/// laudos v5.
fn assembly_v5(
    verified: &VerifiedDecision,
    report_id: Uuid,
    prepared_at: &str,
    modality: ReportModality,
    profiles: &report_requirements::EffectiveProfiles,
    list: &[report_requirements::Derived],
) -> Result<Value> {
    let mut assembly = assembly_v4(verified, report_id, prepared_at, modality, profiles, list)?;
    assembly["assembly_version"] = json!(5);
    if report_requirements::sections(list).contains("k") {
        memory_blocks(&mut assembly)?.extend(report_inference::blocks(verified));
    }
    Ok(assembly)
}

/// Montagem 4, congelada: a 3 com `report_kind`, a alínea em cada seção e só as seções da
/// modalidade. Mudar o conteúdo aqui invalida o selo dos laudos v4.
fn assembly_v4(
    verified: &VerifiedDecision,
    report_id: Uuid,
    prepared_at: &str,
    modality: ReportModality,
    profiles: &report_requirements::EffectiveProfiles,
    list: &[report_requirements::Derived],
) -> Result<Value> {
    let included = report_requirements::sections(list);
    let content = report_content::content(verified, prepared_at)?;
    let sections: Vec<Value> = content
        .sections
        .into_iter()
        .filter(|(item, _)| included.contains(item))
        .map(|(item, mut section)| {
            section["item"] = json!(item);
            section
        })
        .collect();
    let mut assembly = sectionless_v2(verified, report_id, prepared_at, content.named_projections)?;
    assembly["assembly_version"] = json!(4);
    assembly["report_kind"] = json!(modality.as_str());
    assembly["full_report"] = json!({"sections": sections});
    if included.contains("k") {
        attach_support(verified, &mut assembly)?;
    }
    if modality == ReportModality::Simplified {
        let statement = report_requirements::simplified_statement(profiles, list);
        if let Some(sections) = assembly["full_report"]["sections"].as_array_mut() {
            sections.insert(0, statement);
        }
    }
    Ok(assembly)
}

/// Builds the canonical `ReportAssembly` JSON payload of a modality and its SHA-256 hash.
pub fn build_assembly_payload(
    verified: &VerifiedDecision,
    report_id: Uuid,
    prepared_at: &str,
    modality: ReportModality,
) -> Result<(Value, String)> {
    let prepared = prepare(verified, report_id, prepared_at, modality)?;
    Ok((prepared.assembly, prepared.hash))
}

/// Montagem 3, congelada: a 2 acrescida da memória do suporte multivariado do avaliando (#676),
/// sem modalidade. Mudar o conteúdo aqui invalida o selo dos laudos v3.
fn assembly_v3(verified: &VerifiedDecision, report_id: Uuid, prepared_at: &str) -> Result<Value> {
    let mut assembly = assembly_v2(verified, report_id, prepared_at)?;
    assembly["assembly_version"] = json!(3);
    attach_support(verified, &mut assembly)?;
    Ok(assembly)
}

/// Montagem 2, congelada: laudo completo (NBR 14653-2:2011, 10.1 g a m) sem modalidade. É a
/// montagem 1 acrescida das seções, sem o mesmo número repetido como unitário e total e com o
/// método conforme a família da execução. Mudar o conteúdo aqui invalida o selo dos laudos v2.
fn assembly_v2(verified: &VerifiedDecision, report_id: Uuid, prepared_at: &str) -> Result<Value> {
    let content = report_content::content(verified, prepared_at)?;
    let mut assembly = sectionless_v2(verified, report_id, prepared_at, content.named_projections)?;
    let sections: Vec<Value> = content.sections.into_iter().map(|(_, section)| section).collect();
    assembly["full_report"] = json!({"sections": sections});
    Ok(assembly)
}

/// Campos da montagem 2 sem as seções, que cada versão escolhe.
fn sectionless_v2(
    verified: &VerifiedDecision,
    report_id: Uuid,
    prepared_at: &str,
    named_projections: Value,
) -> Result<Value> {
    let mut assembly = legacy_assembly(verified, report_id, prepared_at)?;
    let fields = assembly
        .as_object_mut()
        .ok_or_else(|| CoreError::invalid("Montagem documental inválida."))?;
    fields.remove("unit_value");
    fields.remove("total_value");
    fields.insert("assembly_version".into(), json!(2));
    fields.insert(
        "method".into(),
        json!(if verified.frozen.execution.method == ExecutionMethod::Regression {
            "Método comparativo direto de dados de mercado — inferência estatística"
        } else {
            "Método comparativo direto de dados de mercado — tratamento por fatores"
        }),
    );
    fields.insert("named_projections".into(), named_projections);
    Ok(assembly)
}

/// Como um laudo gerado foi selado: a versão da montagem e a modalidade declarada. Laudos
/// anteriores à montagem 4 não declaram modalidade e são completos de versão anterior.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportSeal {
    pub assembly_version: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub modality: Option<ReportModality>,
}

/// A montagem de `build` se o hash canônico dela é o selo esperado.
fn sealed_match(assembly: Result<Value>, expected_hash: &str) -> Option<Value> {
    assembly.ok().filter(|assembly| sealed(assembly).is_ok_and(|hash| hash == expected_hash))
}

/// Modalidade e montagem em que `build` reproduz o selo esperado, se alguma reproduz.
fn modal_match(
    profiles: &report_requirements::EffectiveProfiles,
    expected_hash: &str,
    build: impl Fn(ReportModality, &[report_requirements::Derived]) -> Result<Value>,
) -> Option<(ReportModality, Value)> {
    [ReportModality::Full, ReportModality::Simplified].into_iter().find_map(|modality| {
        let assembly =
            report_requirements::derive(profiles, modality).and_then(|list| build(modality, &list));
        sealed_match(assembly, expected_hash).map(|assembly| (modality, assembly))
    })
}

/// Confere o selo de um laudo pela montagem atual, com a versão do AIMOB gravada na geração
/// (`app_version`, ausente nos laudos anteriores à 7); depois pelas 6, 5 e 4, em cada modalidade,
/// e pelas montagens 3, 2 e 1 com que os laudos anteriores foram selados. Nada é regravado, e a
/// versão do binário que verifica não entra em nenhuma reconstrução. Devolve o selo e a montagem
/// reconstruída que o reproduz, da qual o PDF do laudo é renderizado.
pub fn assembly_matches(
    verified: &VerifiedDecision,
    report_id: Uuid,
    prepared_at: &str,
    app_version: Option<&str>,
    expected_hash: &str,
) -> Result<Option<(ReportSeal, Value)>> {
    if let Ok(profiles) = report_requirements::effective_profiles(&verified.frozen) {
        let modal_seal = |version, (modality, assembly)| {
            (ReportSeal { assembly_version: version, modality: Some(modality) }, assembly)
        };
        if let Some(app_version) = app_version {
            for (version, build) in VERSIONED_ASSEMBLIES {
                let matched = modal_match(&profiles, expected_hash, |modality, list| {
                    build(verified, report_id, prepared_at, modality, &profiles, list, app_version)
                });
                if let Some(matched) = matched {
                    return Ok(Some(modal_seal(version, matched)));
                }
            }
        }
        for (version, build) in MODAL_ASSEMBLIES {
            let frozen = modal_match(&profiles, expected_hash, |modality, list| {
                build(verified, report_id, prepared_at, modality, &profiles, list)
            });
            if let Some(frozen) = frozen {
                return Ok(Some(modal_seal(version, frozen)));
            }
        }
    }
    type Builder = fn(&VerifiedDecision, Uuid, &str) -> Result<Value>;
    let previous: [(u32, Builder); 3] = [(3, assembly_v3), (2, assembly_v2), (1, legacy_assembly)];
    for (version, build) in previous {
        if let Some(assembly) = sealed_match(build(verified, report_id, prepared_at), expected_hash)
        {
            return Ok(Some((ReportSeal { assembly_version: version, modality: None }, assembly)));
        }
    }
    Ok(None)
}

/// Montagem 1, congelada: qualquer mudança aqui invalida o selo dos laudos já gerados.
fn legacy_assembly(
    verified: &VerifiedDecision,
    report_id: Uuid,
    prepared_at: &str,
) -> Result<Value> {
    let document = &verified.document;
    let decision_body = &verified.decision.document;
    let subject_uuid = verified.decision.subject_id;
    let subject_id = subject_uuid.to_string();

    let dossier_proj = dossier::projection(document, subject_uuid)?;
    let subject = document
        .subjects
        .iter()
        .find(|s| s.id == subject_uuid)
        .ok_or_else(|| CoreError::invalid("Avaliando ausente da decisão."))?;

    let requester = document
        .requester
        .as_ref()
        .map(|r| format!("{}\n{}\n{}", r.name, r.identification, r.contact))
        .unwrap_or_else(|| "Pendência: solicitante não informado.".into());

    let description = subject
        .dossier
        .as_ref()
        .map(|d| {
            let c = &d.characterization;
            let mut text = format!(
                "Endereço: {}\nRegistro: {}\nCaracterização documental: {}\nCaracterização física: {}\nOcupação: {}",
                text_or_pending(&c.address),
                text_or_pending(&c.registration),
                text_or_pending(&c.documentary_description),
                text_or_pending(&c.physical_description),
                text_or_pending(&c.occupation)
            );
            for (section, entry) in &c.sections {
                if !entry.text.trim().is_empty() {
                    text.push_str(&format!("\n{}: {}", capitalized(section.label()), entry.text));
                } else if let Some(reason) = entry.not_applicable_reason.as_deref() {
                    text.push_str(&format!(
                        "\n{}: não se aplica ({})",
                        capitalized(section.label()),
                        text_or_pending(reason)
                    ));
                }
            }
            text
        })
        .unwrap_or_else(|| "Pendência: caracterização do imóvel não informada.".into());

    let diagnosis = dossier_proj["marketDiagnosis"]
        .as_str()
        .unwrap_or("Pendência: diagnóstico de mercado não informado para o avaliando.");

    let mut limitations = vec![format!(
        "Pendências do dossiê: {}",
        dossier_proj["pending"]
            .as_array()
            .map(|v| v.iter().filter_map(Value::as_str).collect::<Vec<_>>().join("; "))
            .unwrap_or_default()
    )];
    for (label, key) in [
        ("Pressupostos compartilhados", "sharedAssumptions"),
        ("Condições limitantes compartilhadas", "sharedLimitations"),
    ] {
        if let Some(value) = dossier_proj[key].as_str() {
            limitations.push(format!("{label}: {value}"));
        }
    }
    if let Some(d) = &subject.dossier {
        limitations.push(format!(
            "Pressupostos: {}\nCondições limitantes: {}",
            text_or_pending(&d.assumptions),
            text_or_pending(&d.limitations)
        ));
        if let Some(inspection) = &d.inspection {
            let technician = decision_body["professionalName"].as_str().unwrap_or_default();
            limitations.push(inspection_statement(inspection, technician));
        }
        if let Some(paradigm) = &d.paradigm {
            limitations.push(paradigm_statement(paradigm, document));
        }
    }

    let basis = verified
        .frozen
        .recognized
        .adoption_basis(&subject_id)
        .map_err(|error| CoreError::invalid(error.to_string()))?;
    let adopted_raw = decision_body["value"]
        .as_str()
        .ok_or_else(|| CoreError::invalid("Valor adotado inválido."))?;
    let adopted_value = format_decimal(adopted_raw);

    let assembly = json!({
        "report_id": report_id,
        "title": document.title,
        "requester": requester,
        "appraisal_code": verified.decision.appraisal_id,
        "revision": verified.frozen.execution.revision,
        "prepared_at": prepared_at,
        "purpose": document.purpose,
        "objective": document.objective,
        "property_description": description,
        "market_diagnosis": diagnosis,
        "dossier": dossier_proj,
        "method": "Método Comparativo Direto de Dados de Mercado",
        "sample_count": basis.sample_count,
        "unit_value": decision_body["value"],
        "total_value": decision_body["value"],
        "currency": document.dependent.unit,
        "adopted_value": adopted_value,
        "adopted_unit": document.dependent.unit,
        "dependent_label": document.dependent.label,
        "responsible_professional": decision_body["professionalName"],
        "professional_registration": decision_body["professionalRegistration"],
        "base_date": document.base_date,
        "statistical_memory": basis.statistics,
        "framing_review": decision_body["framingReview"],
        "decision_id": verified.decision.id,
        "decision_hash": verified.decision.hash,
        "result_hash": decision_body["resultHash"],
        "limitations": limitations.join("\n"),
    });
    Ok(assembly)
}

/// Renders a deterministic DOCX from a canonical assembly JSON payload and validates OPC invariants.
pub fn render_and_validate_docx(assembly_payload: &Value) -> Result<Vec<u8>> {
    let assembly = parse_report_assembly(assembly_payload)?;
    let bytes = render_docx(&assembly);
    validate_docx_invariants(&bytes).map_err(CoreError::integrity)?;
    Ok(bytes)
}

/// Renders the PDF/A-2b of a canonical assembly JSON payload, deterministic like the DOCX.
pub fn render_report_pdf(assembly_payload: &Value) -> Result<Vec<u8>> {
    Ok(render_pdf(&parse_report_assembly(assembly_payload)?)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inspection(value: Value) -> Inspection {
        let mut base = json!({"status": "performed", "performedAt": "2026-11-18",
            "responsible": "Ana Mendes", "reason": "", "limitations": "Sem acesso à cobertura.",
            "evidenceIds": []});
        for (key, field) in value.as_object().into_iter().flatten() {
            base[key] = field.clone();
        }
        serde_json::from_value(base).expect("inspection")
    }

    #[test]
    fn redacao_distingue_vistoria_completa_parcial_e_nao_realizada() {
        let full = inspection_statement(
            &inspection(
                json!({"scope": {"kind": "full"}, "inspector": {"responsibleTechnician": true}}),
            ),
            "Carla Souza",
        );
        assert!(full.starts_with("Vistoria completa realizada em 2026-11-18"));
        assert!(full.contains("pelo responsável técnico do laudo, Carla Souza"));

        let partial = inspection_statement(
            &inspection(json!({
                "scope": {"kind": "partial", "access": ["exterior", "common_areas"],
                    "interiorJustification": "Morador recusou o acesso.",
                    "alternativeSources": "Planta aprovada."},
                "inspector": {"responsibleTechnician": false, "name": "Bruno Lima", "registration": "CREA 1234"}
            })),
            "Carla Souza",
        );
        assert!(partial.starts_with("Vistoria parcial realizada em 2026-11-18"));
        assert!(partial.contains("com acesso por: exterior do imóvel, áreas comuns"));
        assert!(
            partial.contains("Justificativa da falta de acesso interno: Morador recusou o acesso.")
        );
        assert!(partial.contains("Fontes alternativas: Planta aprovada."));
        assert!(partial.contains(
            "por Bruno Lima (CREA 1234), vistoriador distinto do responsável técnico do laudo, Carla Souza"
        ));

        let not_performed = inspection_statement(
            &inspection(json!({"status": "not_performed", "performedAt": null,
                "reason": "Acesso negado.", "limitations": "Sem visita."})),
            "Carla Souza",
        );
        assert!(not_performed.starts_with("Vistoria não realizada."));

        let legacy = inspection_statement(&inspection(json!({})), "Carla Souza");
        assert_eq!(
            legacy,
            "Vistoria realizada em 2026-11-18 por Ana Mendes. Limitações: Sem acesso à cobertura."
        );
    }

    #[test]
    fn redacao_nomeia_paradigma_e_acordo() {
        let document: Document = serde_json::from_value(json!({
            "title": "Caso", "purpose": "Valor", "objective": "Avaliação", "baseDate": "2026-11-21",
            "dependent": {"key": "unit_price", "label": "Valor unitário", "unit": "R$/m²"},
            "variables": [{"key": "area", "label": "Área privativa", "unit": "m²"}],
            "subjects": [], "sample": [], "independentVariables": []
        }))
        .expect("document");
        let mut paradigm: ParadigmSituation = serde_json::from_value(json!({
            "kind": "hypothetical",
            "hypotheses": [{"variableKey": "area", "hypothesis": "120 m² do projeto."}],
            "justification": "Imóvel em construção."
        }))
        .expect("paradigm");
        let unagreed = paradigm_statement(&paradigm, &document);
        assert!(unagreed.starts_with("Situação paradigma hipotética declarada."));
        assert!(unagreed.contains("Hipóteses: Área privativa: 120 m² do projeto."));
        assert!(unagreed.contains("Acordo com o contratante não registrado (pendência)."));

        paradigm.agreement = Some(
            serde_json::from_value(json!({"party": "Banco S.A.", "agreedAt": "2026-11-10",
                "terms": "Imóvel concluído."}))
            .expect("agreement"),
        );
        assert!(paradigm_statement(&paradigm, &document).contains(
            "Acordo com o contratante: Banco S.A. em 2026-11-10. Termos: Imóvel concluído."
        ));
    }
}
