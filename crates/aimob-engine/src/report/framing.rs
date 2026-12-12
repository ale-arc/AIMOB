//! Formats recorded evidence only; never derives a professional grade in the renderer.
use super::docx::escape_xml;
use crate::linear::review_requirements::BREUSCH_GODFREY_EVIDENCE;
use serde_json::Value;

fn paragraph(body: &mut String, text: &str) {
    body.push_str(&format!("<w:p><w:r><w:t>{}</w:t></w:r></w:p>", escape_xml(text)));
}
fn text(value: &Value) -> &str {
    value.as_str().unwrap_or("indisponível")
}
fn number(value: &Value) -> String {
    value
        .as_f64()
        .map(|v| format!("{v:.4}").replace('.', ","))
        .unwrap_or_else(|| "indisponível".into())
}
fn label(value: &Value) -> &str {
    match text(value) {
        "normality" => "Normalidade",
        "homoscedasticity" => "Homocedasticidade",
        "influence" => "Influência",
        "autocorrelation" => "Autocorrelação",
        "multicollinearity" => "Multicolinearidade",
        "outliers" => "Valores atípicos",
        "robust_comparison" => "Comparação clássica e robusta",
        "manual" => "Análise manual documentada",
        "graphical" => "Análise gráfica",
        "statistical" => "Teste estatístico executado",
        "accepted" => "Aceito por julgamento profissional",
        "accepted_with_limitations" => "Aceito com limitações registradas",
        "not_applicable" => "Não aplicável por decisão fundamentada",
        "completed" => "Executado",
        "skipped" => "Não executado",
        "agreement" => "Concordância das classes de significância",
        "divergence" => "Divergência de conclusão",
        "inconclusive" => "Comparação inconclusiva",
        "full_report_modality" => "Modalidade completa do laudo",
        "model_market_coherence_and_elasticities" => "Coerência de mercado e elasticidades",
        "complete_market_addresses_and_sources" => {
            "Endereços completos e fontes dos dados de mercado"
        }
        "adopted_central_tendency" => "Adoção da estimativa de tendência central",
        other => {
            crate::factors::foundation::requirement_label(crate::linear::framing::item_label(other))
        }
    }
}
fn statement(body: &mut String, value: &Value) {
    if let Some(value) = value.get("justification").and_then(Value::as_str) {
        paragraph(body, value);
    }
    if let Some(refs) = value["references"].as_array() {
        paragraph(
            body,
            &format!(
                "Referências: {}",
                refs.iter().filter_map(Value::as_str).collect::<Vec<_>>().join("; ")
            ),
        );
    }
    if let Some(refs) = value["evidenceIds"].as_array() {
        paragraph(
            body,
            &format!(
                "Anexos vinculados: {}",
                refs.iter().filter_map(Value::as_str).collect::<Vec<_>>().join("; ")
            ),
        );
    }
}
/// The Breusch-Godfrey LM(1) as a qualified inferential test, transcribed from the frozen
/// result; a candidate from a result sealed before the qualification is never transcribed.
fn qualified_breusch_godfrey(evidence: &Value) -> Option<String> {
    let bg = &evidence["details"]["tests"]["breusch_godfrey"];
    if bg["qualification"] != "established_by_reference_campaign" {
        return None;
    }
    Some(if bg["execution_status"] == "completed" {
        let decision = match bg["conditional_hypothesis_result"].as_str() {
            Some("rejected") => "rejeita",
            _ => "não rejeita",
        };
        format!(
            "Breusch-Godfrey LM(1), teste inferencial qualificado pela campanha de referência na ordem serial declarada: estatística {}; valor-p {} (qui-quadrado com 1 grau de liberdade); ao alpha serial {}, o teste {} a ausência de autocorrelação de primeira ordem.",
            number(&bg["statistic"]),
            number(&bg["p_value"]),
            number(&bg["significance_level"]),
            decision
        )
    } else {
        format!(
            "Breusch-Godfrey LM(1) sem valor-p: {}",
            bg["unavailable_reason"].as_str().unwrap_or("escopo serial não admitido.")
        )
    })
}
pub fn render(body: &mut String, payload: &Value) {
    paragraph(body, "Enquadramento, precisão e julgamento profissional");
    let review = &payload["framing_review"];
    let document = &review["document"];
    if !document.is_object() {
        paragraph(
            body,
            "Pendência: enquadramento profissional não registrado para esta decisão. Graus candidatos não são graus finais.",
        );
        return;
    }
    let framing = &document["framing"];
    paragraph(
        body,
        &format!(
            "Perfil: {} / {}. SHA-256: {}",
            text(&document["profile"]["label"]),
            text(&document["profile"]["profileVersion"]),
            text(&document["profileHash"])
        ),
    );
    paragraph(
        body,
        &format!(
            "Grau final de fundamentação: {}. Pontuação: {}",
            framing["final_grade"].as_str().unwrap_or("não atingido"),
            number(&framing["points"])
        ),
    );
    paragraph(body, text(&document["justification"]));
    if let Some(source) = document["sourceReviewId"].as_str() {
        paragraph(body, &format!("Conferência de origem (cópia explícita): {source}"));
    }
    if let Some(items) = framing["items"].as_array() {
        for item in items {
            paragraph(
                body,
                &format!(
                    "Item {} ({}) — grau {} / pontos {} / referência {}",
                    text(&item["id"]),
                    label(&item["key"]),
                    item["candidate_grade"].as_str().unwrap_or("não atendido"),
                    number(&item["points"]),
                    text(&item["reference_id"])
                ),
            );
            if let Some(requirements) = item["requirement_by_grade"].as_object() {
                for grade in ["III", "II", "I"] {
                    if let Some(requirement) = requirements.get(grade).and_then(Value::as_str) {
                        paragraph(body, &format!("Exigência do grau {grade}: {requirement}"));
                    }
                }
            } else if let Some(required) = item["required_by_grade"].as_object() {
                for (grade, limit) in required {
                    paragraph(body, &format!("Mínimo de dados para {grade}: {}", number(limit)));
                }
            }
            if !item["observed"].is_null() {
                paragraph(body, &format!("Observado: {}", number(&item["observed"])));
            }
            if item["professional_evidence"].is_object() {
                statement(body, &item["professional_evidence"]);
            } else {
                paragraph(body, "Justificativa: não registrada para este item.");
            }
        }
    }
    if let Some(elements) = document["marketDataEvidence"].as_array() {
        for element in elements {
            paragraph(
                body,
                &format!(
                    "Identificação amostral {}: endereço {}; observação local declarada: {}. Fotografias: {}",
                    text(&element["elementId"]),
                    text(&element["address"]),
                    element["observedLocally"],
                    element["photoEvidenceIds"]
                        .as_array()
                        .map(|ids| ids
                            .iter()
                            .filter_map(Value::as_str)
                            .collect::<Vec<_>>()
                            .join("; "))
                        .unwrap_or_default()
                ),
            );
        }
    }
    let precision = &framing["precision"];
    paragraph(
        body,
        &format!(
            "Precisão: {}. IC {}%. Amplitude {}%. Referência: {}",
            precision["grade"].as_str().unwrap_or("sem classificação"),
            precision["confidence_level"]
                .as_f64()
                .map(|v| number(&serde_json::json!(v * 100.0)))
                .unwrap_or_else(|| "indisponível".into()),
            number(&precision["relative_width"]),
            text(&precision["reference_id"])
        ),
    );
    if let Some(reason) = precision["reason"].as_str() {
        paragraph(body, reason);
    }
    statement(body, &document["precisionJustification"]);
    if document["method"] != "factors" {
        inference_evidence(body, document);
    }
    if let Some(items) = document["additionalRequirements"].as_array() {
        for item in items {
            paragraph(body, label(&item["key"]));
            statement(body, item);
        }
    }
    if document["transformedEstimand"].is_object() {
        paragraph(
            body,
            &format!(
                "Estimando: {}. Limitações: {}",
                text(&document["transformedEstimand"]["estimand"]),
                text(&document["transformedEstimand"]["limitations"])
            ),
        );
    }
    paragraph(
        body,
        &format!(
            "Profissional: {} / registro declarado {}. Autoria autenticada {} em {}",
            text(&document["professionalName"]),
            text(&document["professionalRegistration"]),
            text(&document["actorId"]),
            text(&document["recordedAt"])
        ),
    );
    for (label, value) in [
        ("Julgamento", &review["id"]),
        ("SHA-256 do julgamento", &review["hash"]),
        ("Resultado", &document["resultHash"]),
        ("Snapshot", &document["snapshotHash"]),
    ] {
        paragraph(body, &format!("{label}: {}", text(value)));
    }
    paragraph(
        body,
        "O julgamento registrado não constitui homologação, validação de credencial em conselho ou claim normativo.",
    );
}
/// Extrapolation, diagnostics and the robust comparison a regression review answers; the factor
/// treatment has none of them.
fn inference_evidence(body: &mut String, document: &Value) {
    paragraph(
        body,
        &format!(
            "Extrapolação por avaliando: grau candidato {}",
            document["projection"]["extrapolation_grade"].as_str().unwrap_or("não atendido")
        ),
    );
    if let Some(rows) = document["projection"]["extrapolations"].as_array() {
        for row in rows {
            paragraph(
                body,
                &format!(
                    "{}: avaliando {}; amostra [{}; {}]; fronteira {}; valor na fronteira {}; variação {}%; restrições de representação {} / limites característicos {}.",
                    text(&row["variable"]),
                    number(&row["value"]),
                    number(&row["sample_minimum"]),
                    number(&row["sample_maximum"]),
                    number(&row["frontier_characteristic"]),
                    number(&row["frontier_value"]),
                    number(&row["value_variation_percent"]),
                    row["representation_restriction_met"],
                    row["characteristic_limit_met"]
                ),
            );
        }
    }
    paragraph(
        body,
        &format!(
            "Variação simultânea: {}%",
            number(&document["projection"]["simultaneous_value_variation_percent"])
        ),
    );
    if let Some(reviews) = document["diagnosticReviews"].as_array() {
        for diagnostic in reviews {
            paragraph(
                body,
                &format!(
                    "Diagnóstico {}: procedimento {}; conclusão {}",
                    label(&diagnostic["key"]),
                    label(&diagnostic["procedure"]),
                    label(&diagnostic["conclusion"])
                ),
            );
            statement(body, diagnostic);
            let evidence = &document["diagnosticEvidence"][text(&diagnostic["key"])];
            if evidence.is_object() {
                // The answer stands on the test: the family as a whole is never executed, and its
                // statistic is the descriptive Durbin-Watson.
                if diagnostic["evidenceRef"]["id"] == BREUSCH_GODFREY_EVIDENCE {
                    paragraph(
                        body,
                        &format!(
                            "Evidência descritiva da família: Durbin-Watson {}, sem valor-p.",
                            number(&evidence["statistic"])
                        ),
                    );
                } else {
                    paragraph(
                        body,
                        &format!(
                            "Execução do diagnóstico: {}; estatística {}; valor-p {}.",
                            label(&evidence["execution_status"]),
                            number(&evidence["statistic"]),
                            number(&evidence["p_value"])
                        ),
                    );
                    if let Some(reason) = evidence["unavailable_reason"]
                        .as_str()
                        .or_else(|| evidence["message"].as_str())
                    {
                        paragraph(body, reason);
                    }
                }
                if let Some(line) = qualified_breusch_godfrey(evidence) {
                    paragraph(body, &line);
                }
                if let Some(order) = evidence["details"]["ordered_residuals"].as_array() {
                    for row in order {
                        paragraph(
                            body,
                            &format!(
                                "Série pré-ordenada: elemento {}; posição {}; ajustado {}; resíduo {}.",
                                text(&row["element_id"]),
                                number(&row["position"]),
                                number(&row["fitted"]),
                                number(&row["residual"])
                            ),
                        );
                    }
                }
            }
        }
    }
    if let Some(items) = document["robustComparison"]["items"].as_array() {
        for item in items {
            paragraph(
                body,
                &format!(
                    "Comparação da regressora {}: p clássico {}; p HC3 {}; resultado {}.",
                    text(&item["variable"]),
                    number(&item["classical_p_value"]),
                    number(&item["robust_p_value"]),
                    label(&item["status"])
                ),
            );
        }
    }
    paragraph(
        body,
        &format!(
            "Comparação clássica / HC3: {}. Evidência paralela, sem substituição do enquadramento clássico.",
            label(&document["robustComparison"]["status"])
        ),
    );
    if let Some(reason) = document["robustComparison"]["model_reason"].as_str() {
        paragraph(body, reason);
    }
}
