//! Transcreve as seções do laudo completo montadas pelo núcleo (NBR 14653-2:2011, 10.1 g a m).
//!
//! O núcleo decide o conteúdo, a ordem e o texto de cada ausência; aqui só se transcreve em
//! blocos. Nenhuma estatística é calculada e nenhum valor é decidido neste módulo.

use super::{
    blocks::{Block, Figure, Table, paragraph},
    chart,
};
use serde_json::Value;

fn strings(value: &Value) -> Vec<String> {
    value
        .as_array()
        .map(|items| items.iter().filter_map(Value::as_str).map(String::from).collect())
        .unwrap_or_default()
}

fn table(blocks: &mut Vec<Block>, block: &Value) {
    let rows = block["rows"].as_array().into_iter().flatten().map(strings).collect();
    blocks.push(Block::Table(Table {
        header: strings(&block["header"]),
        rows,
        first_column_bold: false,
    }));
}

fn chart_block(blocks: &mut Vec<Block>, block: &Value) {
    let points: Vec<(f64, f64)> = block["points"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|pair| Some((pair[0].as_f64()?, pair[1].as_f64()?)))
        .collect();
    blocks.push(Block::Figure(Figure {
        png: chart::scatter_png(&points),
        description: block["description"].as_str().unwrap_or("Gráfico").to_string(),
        caption: block["caption"].as_str().map(String::from),
    }));
}

/// Bloco das seções cujo conteúdo vem de outra parte da montagem.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Embedded {
    Framing,
    Support,
}

/// Transcreve as seções na ordem em que o núcleo as entregou. `embedded` acrescenta, no ponto
/// em que o núcleo o pediu, um bloco que tem composição própria fora das seções: o
/// enquadramento (`framing`) e a memória do suporte (`support`).
pub fn render(
    blocks: &mut Vec<Block>,
    sections: &Value,
    embedded: impl Fn(&mut Vec<Block>, Embedded),
) {
    for section in sections.as_array().into_iter().flatten() {
        if let Some(title) = section["title"].as_str() {
            blocks.push(Block::Heading(title.to_string()));
        }
        for block in section["blocks"].as_array().into_iter().flatten() {
            match block["kind"].as_str() {
                Some("paragraph") => paragraph(blocks, block["text"].as_str().unwrap_or_default()),
                Some("table") => table(blocks, block),
                Some("chart") => chart_block(blocks, block),
                Some("framing") => embedded(blocks, Embedded::Framing),
                Some("support") => embedded(blocks, Embedded::Support),
                _ => {}
            }
        }
    }
}
