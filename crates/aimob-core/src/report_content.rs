//! Conteúdo do laudo completo, seções 10.1 g a m da NBR 14653-2:2011, na ordem da cláusula.
//!
//! Cada seção é transcrita da decisão verificada e da execução congelada. O que o caso não traz
//! aparece como ausência com a razão, nunca como número. O renderizador só escreve os blocos.

use crate::models::ExecutionMethod;
use crate::{
    CoreError, Result,
    adoption::{self, AdoptionView, DecimalInterval, engine_decimal},
    decisions::{VerifiedDecision, parse_adopted_value},
    domain::{Comparable, Document, Subject, Variable},
    report_text::{fixed, grouped},
    variables::{self, Derivation},
};
use aimob_engine::{
    methods::memory::{ModelMemory, PointValue},
    report::chart::axis_range,
};
use rust_decimal::{Decimal, RoundingStrategy};
use serde_json::{Value, json};

const PENDING: &str = "(pendência)";
/// Casas com que estimativas e intervalos do motor aparecem no laudo.
const DISPLAY_DECIMALS: u32 = 2;

pub(crate) fn paragraph(text: impl Into<String>) -> Value {
    json!({"kind": "paragraph", "text": text.into()})
}

pub(crate) fn table(header: Vec<String>, rows: Vec<Vec<String>>) -> Value {
    json!({"kind": "table", "header": header, "rows": rows})
}

fn section(title: &str, blocks: Vec<Value>) -> Value {
    json!({"title": title, "blocks": blocks})
}

fn unavailable(reason: Option<&str>) -> String {
    format!("não disponível: {}", reason.unwrap_or("não publicado pela execução"))
}

/// Decimal do motor (texto canônico) com as casas de exibição, meio para longe do zero.
pub(crate) fn shown(canonical: &str) -> String {
    canonical
        .parse::<Decimal>()
        .map(|value| {
            let rounded = value
                .round_dp_with_strategy(DISPLAY_DECIMALS, RoundingStrategy::MidpointAwayFromZero);
            grouped(&format!("{rounded:.prec$}", prec = DISPLAY_DECIMALS as usize))
        })
        .unwrap_or_else(|_| canonical.to_string())
}

fn shown_interval(interval: Option<&DecimalInterval>, reason: Option<&str>) -> String {
    interval
        .map_or_else(|| unavailable(reason), |i| format!("{} a {}", shown(&i.low), shown(&i.high)))
}

/// Valor lançado na unidade declarada: com as casas do cadastro ou sem arredondar.
fn recorded(value: f64, variable: Option<&Variable>) -> String {
    match variable.and_then(|v| v.decimals) {
        Some(decimals) => fixed(value, decimals as usize),
        None => engine_decimal(value)
            .map(|d| grouped(&d.normalize().to_string()))
            .unwrap_or_else(|_| value.to_string()),
    }
}

fn find<'a>(document: &'a Document, key: &str) -> Option<&'a Variable> {
    std::iter::once(&document.dependent).chain(&document.variables).find(|v| v.key == key)
}

fn titled(document: &Document, key: &str) -> String {
    match find(document, key) {
        Some(v) if v.unit.trim().is_empty() => v.label.clone(),
        Some(v) => format!("{} ({})", v.label, v.unit),
        None if key == "intercept" => "Intercepto".into(),
        None => key.to_string(),
    }
}

fn transformation_label(kind: &str) -> String {
    match kind {
        "identity" => "sem transformação (x)".into(),
        "log" => "logaritmo natural, ln(x)".into(),
        "log10" => "logaritmo decimal, log(x)".into(),
        "inverse" => "inversa, 1/x".into(),
        "square" => "quadrado, x²".into(),
        "sqrt" => "raiz quadrada, √x".into(),
        "inverse_square" => "inversa do quadrado, 1/x²".into(),
        "inverse_sqrt" => "inversa da raiz, 1/√x".into(),
        other => other.into(),
    }
}

fn representation_label(kind: &str) -> &str {
    match kind {
        "quantitative" => "quantitativa",
        "dichotomous" => "dicotômica",
        "proxy" => "proxy",
        "allocated_code" => "código alocado",
        "adjusted_code" => "código ajustado",
        "text" => "texto de identificação",
        other => other,
    }
}

fn is_regression(verified: &VerifiedDecision) -> bool {
    verified.frozen.execution.method == ExecutionMethod::Regression
}

/// Colunas da planilha: Y e as regressoras do modelo; no tratamento por fatores, as variáveis
/// numéricas do cadastro.
fn sheet_keys(document: &Document) -> Vec<String> {
    let regressors: Vec<String> = if document.independent_variables.is_empty() {
        document
            .variables
            .iter()
            .filter(|v| v.representation != "text")
            .map(|v| v.key.clone())
            .collect()
    } else {
        document.independent_variables.clone()
    };
    std::iter::once(document.dependent.key.clone()).chain(regressors).collect()
}

fn method_section(verified: &VerifiedDecision) -> Value {
    let document = &verified.document;
    let used = document.sample.iter().filter(|c| !c.excluded).count();
    let procedure = if is_regression(verified) {
        format!(
            "Procedimento: tratamento científico por inferência estatística (regressão linear), com {used} dados de mercado utilizados."
        )
    } else {
        format!("Procedimento: tratamento por fatores, com {used} dados de mercado utilizados.")
    };
    let justification = if document.method_justification.trim().is_empty() {
        format!("Justificativa da escolha do método e do procedimento: não registrada {PENDING}.")
    } else {
        format!(
            "Justificativa da escolha do método e do procedimento: {}",
            document.method_justification.trim()
        )
    };
    section(
        "Método e procedimento (NBR 14653-2:2011, 10.1 g)",
        vec![
            paragraph("Método: método comparativo direto de dados de mercado."),
            paragraph(procedure),
            paragraph(justification),
        ],
    )
}

fn exclusion_justification(comparable: &Comparable) -> String {
    if !comparable.excluded {
        return String::new();
    }
    let text = comparable.justification.trim();
    let mut out =
        if text.is_empty() { format!("não registrada {PENDING}") } else { text.to_string() };
    if let Some(origin) = &comparable.sanitation {
        out.push_str(&format!(" (saneamento pelo critério {})", origin.criterion));
    }
    out
}

fn data_sheet_section(document: &Document) -> Value {
    let keys = sheet_keys(document);
    let mut header = vec!["Elemento".to_string(), "Estado".to_string()];
    header.extend(keys.iter().map(|key| titled(document, key)));
    header.push("Justificativa da exclusão".into());
    let rows = document
        .sample
        .iter()
        .map(|comparable| {
            let values =
                variables::materialize(document, &comparable.values, &comparable.text_values);
            let mut row = vec![
                comparable.id.clone(),
                if comparable.excluded { "excluído" } else { "ativo" }.to_string(),
            ];
            row.extend(keys.iter().map(|key| {
                values.get(key).map_or_else(|| "—".into(), |v| recorded(*v, find(document, key)))
            }));
            row.push(exclusion_justification(comparable));
            row
        })
        .collect();
    let active = document.sample.iter().filter(|c| !c.excluded).count();
    section(
        "Planilha dos dados utilizados (NBR 14653-2:2011, 10.1 i)",
        vec![
            paragraph(format!(
                "{} dados de mercado registrados: {active} ativos e {} excluídos.",
                document.sample.len(),
                document.sample.len() - active
            )),
            table(header, rows),
        ],
    )
}

fn variable_blocks(
    document: &Document,
    variable: &Variable,
    role: &str,
    transformation: Option<&str>,
) -> Vec<Value> {
    let mut lines = vec![
        format!("Papel: {role}"),
        format!("tipo: {}", representation_label(&variable.representation)),
    ];
    if !variable.unit.trim().is_empty() {
        lines.push(format!("unidade: {}", variable.unit));
    }
    lines.push(format!(
        "transformação: {}",
        transformation
            .map_or("não se aplica ao tratamento por fatores".into(), transformation_label)
    ));
    match &variable.derivation {
        Some(Derivation::Indicator { source, category }) => {
            lines.push(format!("derivada: 1 quando {} = {category}", titled(document, source)))
        }
        Some(Derivation::Product { factors }) => lines.push(format!(
            "derivada: produto de {}",
            factors.iter().map(|f| titled(document, f)).collect::<Vec<_>>().join(" e ")
        )),
        None => {}
    }
    if !variable.description.trim().is_empty() {
        lines.push(format!("descrição: {}", variable.description.trim()));
    }
    let mut blocks =
        vec![paragraph(format!("{} — {}.", titled(document, &variable.key), lines.join("; ")))];
    match &variable.scale {
        Some(scale) => {
            blocks.push(paragraph(format!(
                "Escala: {}. Critério de enquadramento: {}. Fonte: {}.",
                scale.description.trim(),
                scale.criteria.trim(),
                scale.source.trim()
            )));
            blocks.push(table(
                vec!["Código".into(), "Significado".into()],
                scale
                    .codes
                    .iter()
                    .map(|code| vec![recorded(code.value, None), code.meaning.clone()])
                    .collect(),
            ));
        }
        None if !matches!(variable.representation.as_str(), "quantitative" | "text")
            && variable.derivation.is_none() =>
        {
            blocks.push(paragraph(format!(
                "Escala com código, significado e critério de enquadramento: não registrada {PENDING}."
            )))
        }
        None => {}
    }
    blocks
}

fn variables_section(verified: &VerifiedDecision) -> Value {
    let document = &verified.document;
    let regression = is_regression(verified);
    let transformation = |key: &str| {
        regression.then(|| {
            if key == document.dependent.key {
                document.dependent_transformation.as_str()
            } else {
                document.transformations.get(key).map_or("identity", String::as_str)
            }
        })
    };
    let mut blocks = variable_blocks(
        document,
        &document.dependent,
        "variável dependente",
        transformation(&document.dependent.key),
    );
    for key in sheet_keys(document).iter().skip(1) {
        if let Some(variable) = find(document, key) {
            blocks.extend(variable_blocks(
                document,
                variable,
                "variável independente",
                transformation(key),
            ));
        }
    }
    section("Variáveis, critérios e escalas (NBR 14653-2:2011, 10.1 j)", blocks)
}

fn model_blocks(
    verified: &VerifiedDecision,
    subject: &Subject,
    memory: &ModelMemory,
) -> Vec<Value> {
    let document = &verified.document;
    let mut blocks = match &memory.equation {
        Some(equation) => vec![
            paragraph(format!("Equação na escala do valor: {}", equation.dependent_scale)),
            paragraph(format!("Equação na escala de estimação: {}", equation.transformed_scale)),
        ],
        None => vec![paragraph(format!(
            "Equação do modelo: {}",
            unavailable(Some("resultado anterior à publicação da equação; execute novamente"))
        ))],
    };
    let confidence =
        memory.confidence_percent.map(|p| format!(" ({} %)", fixed(p, 0))).unwrap_or_default();
    blocks.push(table(
        vec![
            "Variável".into(),
            "Transformação".into(),
            "Coeficiente".into(),
            "t".into(),
            "Significância (%)".into(),
            format!("Intervalo de confiança do coeficiente{confidence}"),
        ],
        memory
            .coefficients
            .iter()
            .map(|row| {
                vec![
                    titled(document, &row.name),
                    transformation_label(&row.transformation),
                    fixed(row.estimate, 6),
                    row.t_statistic.map_or_else(|| unavailable(None), |t| fixed(t, 4)),
                    row.p_value.map_or_else(|| unavailable(None), |p| fixed(p * 100.0, 4)),
                    row.confidence_interval.map_or_else(
                        || unavailable(None),
                        |(low, high)| format!("{} a {}", fixed(low, 6), fixed(high, 6)),
                    ),
                ]
            })
            .collect(),
    ));
    let optional = |value: Option<f64>, decimals| {
        value.map_or_else(|| unavailable(None), |v| fixed(v, decimals))
    };
    blocks.push(table(
        vec!["Indicador".into(), "Valor".into()],
        vec![
            vec!["R²".into(), fixed(memory.r_squared, 4)],
            vec!["R² ajustado".into(), fixed(memory.adjusted_r_squared, 4)],
            vec!["Estatística F".into(), optional(memory.f_statistic, 4)],
            vec![
                "Significância do modelo (%)".into(),
                optional(memory.model_p_value.map(|p| p * 100.0), 4),
            ],
            vec!["Dados utilizados".into(), memory.observations.len().to_string()],
        ],
    ));
    blocks.extend(coherence_blocks(verified, subject, memory));
    blocks.push(chart_block(document, memory));
    blocks
}

/// 9.2.1.1 b: elasticidades no ponto de estimação e a manifestação de coerência, juntas.
fn coherence_blocks(
    verified: &VerifiedDecision,
    subject: &Subject,
    memory: &ModelMemory,
) -> Vec<Value> {
    let document = &verified.document;
    let mut blocks = vec![paragraph(format!(
        "Elasticidades no ponto de estimação do avaliando {} (variação percentual da estimativa para +1 % na regressora, demais fixas):",
        subject.designation
    ))];
    match &memory.elasticities {
        Some(map) => blocks.push(table(
            vec!["Variável".into(), "Elasticidade".into()],
            map.iter()
                .map(|(key, value)| {
                    vec![
                        titled(document, key),
                        match value {
                            PointValue::Value(v) => fixed(*v, 4),
                            PointValue::Unavailable(reason) => unavailable(Some(reason)),
                        },
                    ]
                })
                .collect(),
        )),
        None => blocks.push(paragraph(unavailable(Some(
            "resultado anterior à publicação das elasticidades por avaliando; execute novamente",
        )))),
    }
    let result_hash = verified.frozen.execution.result_hash.as_deref();
    let verdicts: Vec<_> = document
        .model_coherence
        .iter()
        .filter(|v| Some(v.result_hash.as_str()) == result_hash)
        .collect();
    if verdicts.is_empty() {
        blocks.push(paragraph(format!(
            "Manifestação de coerência por variável: não registrada para esta execução {PENDING}."
        )));
    }
    for verdict in verdicts {
        let reading = match verdict.verdict {
            crate::model_behavior::CoherenceVerdictKind::Coherent => "coerente com o mercado",
            crate::model_behavior::CoherenceVerdictKind::NotCoherent => {
                "não coerente com o mercado"
            }
        };
        blocks.push(paragraph(format!(
            "Coerência de {}: {reading}. {}",
            titled(document, &verdict.variable),
            verdict.justification.trim()
        )));
    }
    let framing = &verified.decision.document["framingReview"]["document"];
    let statement = framing["additionalRequirements"].as_array().and_then(|items| {
        items
            .iter()
            .find(|item| item["key"] == "model_market_coherence_and_elasticities")
            .and_then(|item| item["justification"].as_str())
    });
    if let Some(statement) = statement {
        blocks.push(paragraph(format!("Manifestação registrada no enquadramento: {statement}")));
    }
    blocks
}

fn chart_block(document: &Document, memory: &ModelMemory) -> Value {
    let points: Vec<(f64, f64)> =
        memory.observations.iter().map(|o| (o.observed, o.estimated)).collect();
    let (low, high) = axis_range(&points);
    json!({
        "kind": "chart",
        "points": points.iter().map(|(x, y)| [x, y]).collect::<Vec<_>>(),
        "description": "Gráfico de preços observados contra valores estimados",
        "caption": format!(
            "Gráfico de aderência: preços observados na abscissa e valores estimados na ordenada, ambos em {}, na mesma escala de {} a {}; a diagonal é a reta de referência (estimado = observado). {} dados utilizados.",
            document.dependent.unit,
            fixed(low, 2),
            fixed(high, 2),
            points.len()
        ),
    })
}

fn projection_table(subject: &Subject, view: &AdoptionView) -> Value {
    let reason = |key: &str| view.unavailable_reasons.get(key).map(String::as_str);
    let admissible = &view.admissible_value_interval;
    table(
        vec![
            "Designação".into(),
            format!("Estimativa ({})", view.unit),
            "Intervalo de confiança".into(),
            "Intervalo de predição".into(),
            "Campo de arbítrio".into(),
            "Intervalo admissível (valor de mercado)".into(),
        ],
        vec![vec![
            subject.designation.clone(),
            shown(&view.point_estimate),
            shown_interval(view.confidence_interval.as_ref(), reason("confidence_interval")),
            shown_interval(view.prediction_interval.as_ref(), reason("prediction_interval")),
            shown_interval(view.arbitration_interval.as_ref(), reason("arbitration_interval")),
            shown_interval(admissible.market_value.as_ref(), reason("market_value")),
        ]],
    )
}

fn adopted(verified: &VerifiedDecision) -> Result<Decimal> {
    let raw = verified.decision.document["value"]
        .as_str()
        .ok_or_else(|| CoreError::invalid("Valor adotado inválido."))?;
    parse_adopted_value(raw)
}

/// Valor adotado escrito com a sua própria precisão (no mínimo centavos, sem arredondar).
fn adopted_text(value: Decimal) -> String {
    grouped(&format!("{value:.prec$}", prec = (value.scale() as usize).max(2)))
}

fn rounding_rule(value: Decimal) -> String {
    format!(
        "Regra de arredondamento: o valor adotado é o registrado pelo profissional, com {} casa(s) decimal(is), sem arredondamento automático; estimativas e intervalos do modelo aparecem com {DISPLAY_DECIMALS} casas, arredondamento de meio para longe do zero.",
        value.scale()
    )
}

fn adoption_blocks(verified: &VerifiedDecision, value: Decimal) -> Vec<Value> {
    let body = &verified.decision.document;
    let unit = &verified.document.dependent.unit;
    let mut blocks = vec![
        paragraph(format!("Valor adotado: {} {unit}.", adopted_text(value))),
        paragraph(format!(
            "Justificativa do valor adotado: {}",
            body["justification"].as_str().unwrap_or_default().trim()
        )),
    ];
    let arbitration = &body["arbitration"];
    if let Some(insufficiency) = arbitration["insufficiency"]["justification"].as_str() {
        blocks.push(paragraph(format!(
            "Valor fora do campo de arbítrio, com a insuficiência do campo consignada (8.2.1.5.3): {insufficiency}"
        )));
    } else if arbitration["interval"].is_object() {
        blocks.push(paragraph("Valor adotado dentro do campo de arbítrio (8.2.1.5)."));
    } else if let Some(reason) = arbitration["unavailableReason"].as_str() {
        blocks.push(paragraph(format!("Campo de arbítrio: {}", unavailable(Some(reason)))));
    }
    blocks.push(paragraph(rounding_rule(value)));
    blocks
}

fn memory_section(
    verified: &VerifiedDecision,
    subject: &Subject,
    view: &AdoptionView,
    value: Decimal,
) -> Value {
    let mut blocks = match verified.frozen.recognized.model_memory(&subject.id.to_string()) {
        Some(memory) => model_blocks(verified, subject, &memory),
        None => vec![paragraph(format!(
            "Memória do modelo de regressão: {}",
            unavailable(Some(
                "a execução é tratamento por fatores; a memória de fatores é objeto do laudo de fatores"
            ))
        ))],
    };
    blocks.push(paragraph("Projeção do valor do avaliando:"));
    blocks.push(projection_table(subject, view));
    blocks.extend(adoption_blocks(verified, value));
    section(MEMORY_SECTION_TITLE, blocks)
}

/// Título da seção 10.1 k; a montagem 3 acrescenta a ela a memória do suporte multivariado.
pub const MEMORY_SECTION_TITLE: &str =
    "Tratamento dos dados e memória de cálculo (NBR 14653-2:2011, 10.1 k)";

/// Unidade do total quando Y é unitário: o numerador da unidade declarada ("R$/m²" → "R$").
fn total_unit(unit: &str) -> &str {
    unit.split('/').next().unwrap_or(unit).trim()
}

fn result_section(verified: &VerifiedDecision, subject: &Subject, value: Decimal) -> Value {
    let document = &verified.document;
    let unit = &document.dependent.unit;
    let mut blocks = Vec::new();
    match document.dependent_category.as_deref() {
        Some("unit") => {
            blocks.push(paragraph(format!("Valor unitário: {} {unit}.", adopted_text(value))));
            let conversion = value
                .to_string()
                .parse::<f64>()
                .ok()
                .and_then(|modeled| variables::convert(document, subject, modeled));
            match conversion.and_then(|c| Some((engine_decimal(c.base_value).ok()?, c))) {
                Some((base, conversion)) => {
                    let total = (value * base.normalize())
                        .round_dp_with_strategy(value.scale(), RoundingStrategy::MidpointAwayFromZero);
                    blocks.push(paragraph(format!(
                        "Valor total: {} {} = valor unitário × {} ({} {}), com a precisão do valor adotado.",
                        adopted_text(total),
                        total_unit(unit),
                        conversion.base_label,
                        grouped(&base.normalize().to_string()),
                        conversion.base_unit
                    )));
                }
                None => blocks.push(paragraph(format!(
                    "Valor total: {}",
                    unavailable(Some(&format!(
                        "variável-base do avaliando não declarada {PENDING}"
                    )))
                ))),
            }
        }
        Some("total") => {
            blocks.push(paragraph(format!("Valor total: {} {unit}.", adopted_text(value))))
        }
        _ => blocks.push(paragraph(format!(
            "Valor adotado: {} {unit}. Categoria de Y (unitário ou total) não declarada {PENDING}; o laudo não deriva o valor total.",
            adopted_text(value)
        ))),
    }
    blocks.push(paragraph(format!("Data de referência: {}.", document.base_date)));
    section("Resultado e data de referência (NBR 14653-2:2011, 10.1 l)", blocks)
}

fn closing_section(verified: &VerifiedDecision, prepared_at: &str) -> Value {
    let body = &verified.decision.document;
    // A cidade é selada na decisão; decisões anteriores a esse registro não a trazem.
    let place = match body["preparationCity"].as_str().map(str::trim) {
        Some("") => {
            format!("Local de elaboração: cidade não registrada no perfil local {PENDING}.")
        }
        Some(city) => format!("Local de elaboração: {city}."),
        None => format!(
            "Local de elaboração: decisão registrada antes do registro da cidade; registre nova decisão {PENDING}."
        ),
    };
    let date = prepared_at.get(..10).unwrap_or(prepared_at);
    section(
        "Local, data e responsável técnico (NBR 14653-2:2011, 10.1 m)",
        vec![
            paragraph(place),
            paragraph(format!("Data de elaboração: {date}.")),
            paragraph(format!(
                "Responsável técnico: {}, registro profissional {}.",
                body["professionalName"].as_str().unwrap_or_default(),
                body["professionalRegistration"].as_str().unwrap_or_default()
            )),
        ],
    )
}

/// Conteúdo do laudo completo que entra na montagem selada.
pub struct Content {
    /// Seções na ordem de 10.1 g a m, cada uma com a sua alínea; a h (especificação) é o
    /// enquadramento já existente, escrito pelo renderizador no ponto indicado.
    pub sections: Vec<(&'static str, Value)>,
    /// Linha da tabela de projeções do contrato de montagem, com IC ou a razão da ausência.
    pub named_projections: Value,
}

/// Monta o conteúdo do laudo completo da decisão verificada, sem recalcular nada.
pub fn content(verified: &VerifiedDecision, prepared_at: &str) -> Result<Content> {
    let subject = verified
        .document
        .subjects
        .iter()
        .find(|s| s.id == verified.decision.subject_id)
        .ok_or_else(|| CoreError::invalid("Avaliando ausente da decisão."))?;
    let value = adopted(verified)?;
    let view = adoption::view(&verified.frozen, subject.id)?;
    let sections = vec![
        ("g", method_section(verified)),
        (
            "h",
            section(
                "Especificação da avaliação (NBR 14653-2:2011, 10.1 h)",
                vec![json!({"kind": "framing"})],
            ),
        ),
        ("i", data_sheet_section(&verified.document)),
        ("j", variables_section(verified)),
        ("k", memory_section(verified, subject, &view, value)),
        ("l", result_section(verified, subject, value)),
        ("m", closing_section(verified, prepared_at)),
    ];
    Ok(Content { sections, named_projections: named_projections(subject, &view) })
}

fn named_projections(subject: &Subject, view: &AdoptionView) -> Value {
    let reason = view.unavailable_reasons.get("confidence_interval").map(String::as_str);
    let (low, high) = match &view.confidence_interval {
        Some(interval) => (shown(&interval.low), shown(&interval.high)),
        None => (unavailable(reason), unavailable(reason)),
    };
    json!([{
        "designation": subject.designation,
        "estimate": shown(&view.point_estimate),
        "confidence_low": low,
        "confidence_high": high,
    }])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exibe_decimais_do_motor_com_duas_casas_e_meio_para_longe_do_zero() {
        assert_eq!(shown("6523.41500000"), "6.523,42");
        assert_eq!(shown("-0.00500000"), "-0,01");
        assert_eq!(
            shown_interval(None, Some("Amostra pequena.")),
            "não disponível: Amostra pequena."
        );
    }

    #[test]
    fn valor_adotado_mantem_a_propria_precisao() {
        assert_eq!(adopted_text("6500".parse().unwrap()), "6.500,00");
        assert_eq!(adopted_text("6523.413".parse().unwrap()), "6.523,413");
        assert_eq!(total_unit("R$/m²"), "R$");
        assert_eq!(total_unit("R$"), "R$");
    }
}
