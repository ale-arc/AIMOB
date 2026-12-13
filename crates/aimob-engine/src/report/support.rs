//! Memória do suporte multivariado do avaliando (#676). Formata números e estados publicados
//! pelo motor na execução congelada; não recalcula distância, margem nem alavancagem.
use super::blocks::{Block, paragraph};
use serde_json::Value;

/// Número em formato brasileiro, arredondado só para apresentação.
fn number(value: &Value) -> String {
    value
        .as_f64()
        .map(|v| {
            let text = format!("{v:.6}");
            let text = text.trim_end_matches('0').trim_end_matches('.');
            text.replace('.', ",")
        })
        .unwrap_or_else(|| "indisponível".into())
}

/// Seis dígitos significativos: margens e distâncias pequenas não viram zero na memória.
fn significant(value: &Value) -> String {
    match value.as_f64() {
        Some(v) if v != 0.0 && v.is_finite() => {
            let decimals = (5 - v.abs().log10().floor() as i32).clamp(0, 20) as usize;
            let text = format!("{v:.decimals$}");
            let text = if text.contains('.') {
                text.trim_end_matches('0').trim_end_matches('.')
            } else {
                &text
            };
            text.replace('.', ",")
        }
        _ => number(value),
    }
}

fn coverage_status(code: &Value) -> &str {
    match code.as_str() {
        Some("observed") => "observada",
        Some("not_observed") => "não observada",
        Some("outside_declared_domain") => "fora do domínio declarado",
        Some("semantics_unavailable") => {
            "sem semântica declarada, cobertura de domínio não avaliável"
        }
        _ => "indisponível",
    }
}

fn list(value: &Value) -> String {
    let items: Vec<String> = value
        .as_array()
        .map(|items| {
            items.iter().map(|v| v.as_str().map_or_else(|| number(v), String::from)).collect()
        })
        .unwrap_or_default();
    if items.is_empty() { "nenhum".into() } else { items.join(", ") }
}

fn status(block: &Value) -> String {
    match block["status"].as_str() {
        Some("computed") => "calculado".into(),
        Some("not_applicable") => {
            format!("não aplicável — {}", block["reason"].as_str().unwrap_or_default())
        }
        _ => {
            format!("indisponível — {}", block["reason"].as_str().unwrap_or("motivo não informado"))
        }
    }
}

fn membership(code: &Value) -> &str {
    match code.as_str() {
        Some("interior") => "interior",
        Some("boundary") => "fronteira",
        Some("exterior") => "exterior",
        Some("inside") => "dentro, com a fronteira incluída",
        Some("outside") => "fora",
        _ => "indisponível",
    }
}

/// Seção "Suporte multivariado do avaliando", quando a execução publicou o bloco, seguida das
/// anotações profissionais que a montagem transcreveu (montagem 6, #752).
pub fn render(body: &mut Vec<Block>, payload: &Value) {
    let support = &payload["support_memory"];
    if !support.is_object() {
        return;
    }
    memory(body, support);
    notes(body, &payload["support_notes"]);
}

fn block_label(code: &Value) -> &str {
    match code.as_str() {
        Some("ranges") => "Faixas",
        Some("coverage") => "Categorias e combinação",
        Some("leverage") => "Alavancagem do ponto projetado",
        Some("neighbors") => "Vizinhança",
        Some("hull") => "Envoltório conjunto",
        _ => "Bloco não identificado",
    }
}

/// Leitura do avaliador por bloco, com a execução em que foi registrada. Não altera o diagnóstico.
fn notes(body: &mut Vec<Block>, notes: &Value) {
    let Some(notes) = notes.as_array().filter(|notes| !notes.is_empty()) else {
        return;
    };
    body.push(Block::BoldParagraph("Anotações profissionais sobre o suporte".to_string()));
    paragraph(
        body,
        "Leitura do responsável técnico, ancorada no selo do resultado e no hash do suporte; não altera amostra, modelo, valor adotado nem grau.",
    );
    for note in notes {
        paragraph(
            body,
            &format!(
                "{} (anotação registrada sobre a execução {}): {}",
                block_label(&note["block"]),
                note["execution_id"].as_str().unwrap_or_default(),
                note["note"].as_str().unwrap_or_default(),
            ),
        );
    }
}

fn memory(body: &mut Vec<Block>, support: &Value) {
    body.push(Block::Heading(
        "Suporte multivariado do avaliando (evidência complementar)".to_string(),
    ));
    if support["status"] == "unavailable" {
        paragraph(
            body,
            &format!("Indisponível: {}", support["reason"].as_str().unwrap_or_default()),
        );
        return;
    }
    paragraph(body, support["scope"].as_str().unwrap_or_default());
    let contract = &support["contract"];
    let policy = &support["policy"];
    paragraph(
        body,
        &format!(
            "Contrato {} {} (SHA-256 {}); política {} {} (SHA-256 {}), extensão de {}; hash do suporte {}.",
            contract["contract_id"].as_str().unwrap_or_default(),
            contract["contract_version"].as_str().unwrap_or_default(),
            contract["contract_hash"].as_str().unwrap_or_default(),
            policy["policy_id"].as_str().unwrap_or_default(),
            policy["policy_version"].as_str().unwrap_or_default(),
            policy["policy_hash"].as_str().unwrap_or_default(),
            policy["extends"].as_str().unwrap_or_default(),
            support["support_hash"].as_str().unwrap_or_default(),
        ),
    );
    let stratum = &support["stratum"];
    paragraph(
        body,
        &format!(
            "Estrato: {} ({} elemento(s): {}).",
            if stratum["kind"] == "exact_qualitative_tuple" {
                "combinação exata dos estados qualitativos do avaliando"
            } else {
                "amostra ativa congelada"
            },
            stratum["element_count"],
            list(&stratum["element_ids"])
        ),
    );
    for range in support["ranges"]["variables"].as_array().into_iter().flatten() {
        let subject = match range["unavailable_reason"].as_str() {
            Some(reason) if range["transformed"]["subject"].is_null() => {
                format!("indisponível — {reason}")
            }
            _ => number(&range["transformed"]["subject"]),
        };
        paragraph(
            body,
            &format!(
                "Faixa de {}: {} a {} (avaliando {}); transformada {}: {} a {} (avaliando {}).",
                range["variable"].as_str().unwrap_or_default(),
                number(&range["original"]["minimum"]),
                number(&range["original"]["maximum"]),
                number(&range["original"]["subject"]),
                range["transformation"].as_str().unwrap_or_default(),
                number(&range["transformed"]["minimum"]),
                number(&range["transformed"]["maximum"]),
                subject,
            ),
        );
    }
    let coverage = &support["coverage"];
    if coverage["status"] == "computed" {
        for variable in coverage["variables"].as_array().into_iter().flatten() {
            let state = &variable["subject_state"];
            paragraph(
                body,
                &format!(
                    "Categoria de {}: {} ({}), {} elemento(s) observado(s); estado {}; semântica {}.",
                    variable["variable"].as_str().unwrap_or_default(),
                    number(&state["value"]),
                    state["meaning"].as_str().unwrap_or("significado não declarado"),
                    state["count"],
                    coverage_status(&state["status"]),
                    variable["semantics_status"].as_str().unwrap_or_default(),
                ),
            );
        }
        let combination = &coverage["combination"];
        paragraph(
            body,
            &format!(
                "Combinação qualitativa do avaliando: {} elemento(s) ({}); {}.",
                combination["count"],
                list(&combination["element_ids"]),
                coverage_status(&combination["status"]),
            ),
        );
    } else {
        paragraph(body, &format!("Cobertura qualitativa: {}.", status(coverage)));
    }
    let leverage = &support["leverage"];
    if leverage["status"] == "computed" {
        paragraph(
            body,
            &format!(
                "Alavancagem do ponto projetado h0 = {} (sem truncamento; não é diagonal da matriz hat do treino); média p/n = {}; razão {}; referência prática {} × p/n = {} (p = {}, n = {}); {}",
                significant(&leverage["value"]),
                significant(&leverage["mean_leverage"]),
                significant(&leverage["ratio_to_mean"]),
                number(&leverage["multiplier"]),
                significant(&leverage["reference"]),
                leverage["parameter_count"],
                leverage["observation_count"],
                leverage["reading"].as_str().unwrap_or_default(),
            ),
        );
    } else {
        paragraph(body, &format!("Alavancagem: {}.", status(leverage)));
    }
    let standardization = &support["standardization"];
    if standardization["status"] == "computed" {
        let parameters: Vec<String> = standardization["parameters"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|item| {
                let key = item["variable"].as_str().unwrap_or_default();
                format!(
                    "{key} ({}): média {}, desvio-padrão {}, avaliando padronizado {}",
                    item["transformation"].as_str().unwrap_or_default(),
                    significant(&item["mean"]),
                    significant(&item["standard_deviation"]),
                    significant(&standardization["subject"][key]),
                )
            })
            .collect();
        paragraph(
            body,
            &format!(
                "Padronização pelo estrato (média e desvio-padrão amostral, n − 1): {}.",
                parameters.join("; ")
            ),
        );
    } else {
        paragraph(body, &format!("Padronização: {}.", status(standardization)));
    }
    let neighbors = &support["neighbors"];
    if neighbors["status"] == "computed" {
        let items: Vec<String> = neighbors["items"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|item| {
                let transformed: Vec<String> = item["transformed"]
                    .as_object()
                    .into_iter()
                    .flatten()
                    .map(|(key, value)| format!("{key} = {}", significant(value)))
                    .collect();
                format!(
                    "{} (distância {}; transformadas: {})",
                    item["element_id"].as_str().unwrap_or_default(),
                    significant(&item["distance"]),
                    transformed.join(", ")
                )
            })
            .collect();
        paragraph(
            body,
            &format!(
                "Vizinhos em {} padronizadas: {}.",
                list(&neighbors["dimensions"]),
                if items.is_empty() { "nenhum".into() } else { items.join("; ") }
            ),
        );
    } else {
        paragraph(body, &format!("Vizinhança: {}.", status(neighbors)));
    }
    let hull = &support["hull"];
    if hull["status"] == "computed" && hull["method"] == "linear_programming" {
        paragraph(
            body,
            &format!(
                "Envoltório convexo em {}, por programação linear: {}; tolerância de fronteira {}. Margem conjunta indisponível: {} {}",
                list(&hull["dimensions"]),
                membership(&hull["membership"]),
                significant(&hull["tolerance"]),
                hull["margin_reason"].as_str().unwrap_or("motivo não informado."),
                hull["scope_note"].as_str().unwrap_or_default(),
            ),
        );
    } else if hull["status"] == "computed" {
        paragraph(
            body,
            &format!(
                "Envoltório convexo em {}: {}; margem conjunta {} (adimensional, coordenadas padronizadas; tolerância de fronteira {}). {}",
                list(&hull["dimensions"]),
                membership(&hull["membership"]),
                significant(&hull["margin"]),
                significant(&hull["tolerance"]),
                hull["scope_note"].as_str().unwrap_or_default(),
            ),
        );
    } else {
        paragraph(body, &format!("Envoltório convexo: {}.", status(hull)));
    }
    for omitted in hull["omitted_dimensions"].as_array().into_iter().flatten() {
        paragraph(
            body,
            &format!(
                "Fora da geometria contínua: {} — {}",
                omitted["variable"].as_str().unwrap_or_default(),
                omitted["reason"].as_str().unwrap_or_default()
            ),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn joined(blocks: &[Block]) -> String {
        blocks.iter().flat_map(Block::texts).collect::<Vec<_>>().join("\n")
    }

    #[test]
    fn formata_numeros_em_portugues_e_preserva_indisponibilidade() {
        assert_eq!(number(&json!(1.25)), "1,25");
        assert_eq!(number(&json!(3.0)), "3");
        assert_eq!(number(&Value::Null), "indisponível");
        assert_eq!(significant(&json!(-0.000000012345678)), "-0,0000000123457");
        assert_eq!(significant(&json!(-1.6020746074632004)), "-1,60207");
        assert_eq!(significant(&json!(1e-9)), "0,000000001");
        assert_eq!(significant(&json!(0.0)), "0");
        assert_eq!(
            coverage_status(&json!("semantics_unavailable")),
            "sem semântica declarada, cobertura de domínio não avaliável"
        );
        let mut body = Vec::new();
        render(
            &mut body,
            &json!({"support_memory":{"scope":"Escopo","contract":{},"policy":{},"stratum":{"kind":"active_sample","element_count":0,"element_ids":[]},
                "ranges":{"variables":[]},"coverage":{"status":"not_applicable","reason":"Sem qualitativa."},
                "leverage":{"status":"computed","value":1.5,"mean_leverage":0.25,"ratio_to_mean":6.0,"multiplier":2,"reference":0.5,
                    "parameter_count":2,"observation_count":8,"reading":"Acima da referência prática de alavancagem."},
                "neighbors":{"status":"unavailable","reason":"Estrato vazio."},
                "hull":{"status":"unavailable","reason":"Pontos insuficientes."}}}),
        );
        assert!(joined(&body).contains("h0 = 1,5"));
        assert!(joined(&body).contains("Acima da referência prática de alavancagem."));
        assert!(joined(&body).contains("Envoltório convexo: indisponível — Pontos insuficientes."));
        assert!(!joined(&body).to_lowercase().contains("risco alto"));
        assert!(!joined(&body).contains("Anotações profissionais"));
    }

    #[test]
    fn pertenca_por_programacao_linear_leva_o_motivo_da_margem() {
        let text = |membership: &str| {
            let mut body = Vec::new();
            render(
                &mut body,
                &json!({"support_memory": {"hull": {"status": "computed", "method": "linear_programming",
                    "dimensions": ["a", "b", "c", "d"], "membership": membership, "margin": null,
                    "margin_reason_code": "facet_dimension_limit", "margin_reason": "Margem só até 3 dimensões.",
                    "tolerance": 1e-9, "scope_note": "Todas as regressoras."}}}),
            );
            joined(&body)
        };
        assert!(text("inside").contains(
            "Envoltório convexo em a, b, c, d, por programação linear: dentro, com a fronteira incluída; tolerância de fronteira 0,000000001. Margem conjunta indisponível: Margem só até 3 dimensões. Todas as regressoras."
        ));
        assert!(text("outside").contains("por programação linear: fora; tolerância"));
    }

    #[test]
    fn anotacoes_seguem_a_memoria_com_bloco_e_execucao() {
        let mut body = Vec::new();
        render(
            &mut body,
            &json!({"support_memory": {"status": "unavailable", "reason": "Sem regressão."},
                "support_notes": [{"block": "hull", "execution_id": "e-1", "note": "Coletar <mais> dados."}]}),
        );
        let memory = joined(&body).find("Indisponível: Sem regressão.").expect("memória");
        let notes =
            joined(&body).find("Anotações profissionais sobre o suporte").expect("anotações");
        assert!(memory < notes);
        assert!(joined(&body).contains(
            "Envoltório conjunto (anotação registrada sobre a execução e-1): Coletar <mais> dados."
        ));

        let mut orphan = Vec::new();
        render(&mut orphan, &json!({"support_notes": [{"block": "hull", "note": "Sem memória."}]}));
        assert!(orphan.is_empty(), "sem memória do suporte não há anotação");
    }
}
