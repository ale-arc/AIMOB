//! Prévia da importação de uma planilha de preços para uma fonte de custo (C1).
//!
//! A prévia lê as linhas já extraídas da planilha com o mapeamento explícito de colunas e mostra
//! o que entraria na fonte: linhas aceitas, linhas recusadas e em branco, preços ausentes,
//! duplicidades e totais de conferência. Não muda o caso: aplicar a prévia é editar a fonte, e a
//! fonte só vale quando a revisão é confirmada. Preço ausente fica pendente, nunca zero.

use crate::{CoreError, Result, pt_br_decimal};
use aimob_engine::financial::{
    cost::{BudgetRow, CubRow, ImportLocale, Price, SourceData},
    decimal,
};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Máximo de linhas de dados e de colunas lidas.
pub const MAX_ROWS: usize = 20000;
pub const MAX_COLUMNS: usize = 250;

/// Tipo da fonte que a planilha alimenta.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SourceKind {
    Budget,
    Cub,
}

impl SourceKind {
    /// Campos da fonte: obrigatórios e opcionais.
    fn fields(self) -> (&'static [&'static str], &'static [&'static str]) {
        match self {
            Self::Budget => (&["id", "serviceKey", "description", "unit", "unitCost"], &["code"]),
            Self::Cub => {
                (&["id", "standardProject", "constructionStandard", "series", "unitCost"], &[])
            }
        }
    }
}

/// Linhas da planilha (a primeira é o cabeçalho) e o mapeamento campo → coluna.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ImportRequest {
    pub kind: SourceKind,
    pub locale: ImportLocale,
    pub rows: Vec<Vec<String>>,
    pub mapping: BTreeMap<String, String>,
}

/// Natureza de um apontamento da prévia.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum IssueCode {
    /// Linha sem nenhum valor: não entra e é contada.
    BlankRow,
    /// Campo obrigatório vazio: a linha não entra.
    MissingValue,
    /// Preço ausente: a linha entra com preço pendente, nunca zero.
    MissingPrice,
    /// Preço ilegível, ambíguo ou negativo: a linha não entra.
    InvalidPrice,
    /// Identificador ou serviço já visto: a segunda linha não entra.
    Duplicate,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Issue {
    /// Linha da planilha, contando o cabeçalho como 1.
    pub row: usize,
    pub code: IssueCode,
    pub message: String,
}

/// Totais de conferência contra a planilha de origem.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Totals {
    pub read: usize,
    pub accepted: usize,
    pub rejected: usize,
    pub blank: usize,
    pub pending_prices: usize,
    /// Soma exata dos preços declarados aceitos, para conferir com a planilha.
    pub declared_unit_cost_sum: String,
}

/// O que entraria na fonte; nada é aplicado ao caso.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ImportPreview {
    pub data: SourceData,
    pub issues: Vec<Issue>,
    pub totals: Totals,
}

fn price(cell: &str, locale: ImportLocale) -> std::result::Result<Price, String> {
    if cell.trim().is_empty() {
        return Ok(Price::Pending { reason: "Preço ausente na planilha importada.".into() });
    }
    let canonical = match locale {
        ImportLocale::PtBr => pt_br_decimal::canonical(cell)?,
        ImportLocale::Canonical => cell.trim().to_string(),
    };
    let value = decimal::parse(&canonical).map_err(|error| error.to_string())?;
    if value < Decimal::ZERO {
        return Err("Preço negativo não é custo de entrada.".into());
    }
    Ok(Price::Declared { value: value.normalize().to_string() })
}

/// Confere o mapeamento e monta a prévia, sem alterar nenhum caso.
pub fn preview(request: &ImportRequest) -> Result<ImportPreview> {
    let (required, optional) = request.kind.fields();
    if let Some(unknown) = request
        .mapping
        .keys()
        .find(|field| !required.contains(&field.as_str()) && !optional.contains(&field.as_str()))
    {
        return Err(CoreError::invalid(format!(
            "Campo {unknown} não pertence a este tipo de fonte."
        )));
    }
    let Some((header, data)) = request.rows.split_first() else {
        return Err(CoreError::invalid("A planilha não tem cabeçalho."));
    };
    if header.len() > MAX_COLUMNS || data.len() > MAX_ROWS {
        return Err(CoreError::invalid("A planilha excede 250 colunas ou 20000 linhas de dados."));
    }
    let mut columns = BTreeMap::new();
    for field in required.iter().chain(optional) {
        let Some(name) = request.mapping.get(*field) else {
            if required.contains(field) {
                return Err(CoreError::invalid(format!("Mapeie a coluna do campo {field}.")));
            }
            continue;
        };
        let matches: Vec<_> =
            header.iter().enumerate().filter(|(_, cell)| cell.trim() == name.trim()).collect();
        let [(index, _)] = matches.as_slice() else {
            return Err(CoreError::invalid(format!(
                "A coluna \"{name}\" do campo {field} não existe ou se repete no cabeçalho."
            )));
        };
        columns.insert(*field, *index);
    }
    let cell = |row: &[String], field: &str| -> String {
        columns
            .get(field)
            .and_then(|index| row.get(*index))
            .map(|value| value.trim().to_string())
            .unwrap_or_default()
    };
    let mut issues = Vec::new();
    let mut ids = BTreeSet::new();
    let mut services = BTreeSet::new();
    let mut budget = Vec::new();
    let mut cub = Vec::new();
    let mut totals = Totals {
        read: data.len(),
        accepted: 0,
        rejected: 0,
        blank: 0,
        pending_prices: 0,
        declared_unit_cost_sum: "0".into(),
    };
    let mut sum = Decimal::ZERO;
    for (offset, row) in data.iter().enumerate() {
        let line = offset + 2;
        let mut reject = |code, message: String| {
            issues.push(Issue { row: line, code, message });
        };
        if row.iter().all(|value| value.trim().is_empty()) {
            totals.blank += 1;
            reject(IssueCode::BlankRow, "Linha em branco; não entra na fonte.".into());
            continue;
        }
        if let Some(field) = required
            .iter()
            .filter(|field| **field != "unitCost")
            .find(|field| cell(row, field).is_empty())
        {
            totals.rejected += 1;
            reject(IssueCode::MissingValue, format!("Campo {field} vazio; a linha não entra."));
            continue;
        }
        let unit_cost = match price(&cell(row, "unitCost"), request.locale) {
            Ok(price) => price,
            Err(message) => {
                totals.rejected += 1;
                reject(IssueCode::InvalidPrice, message);
                continue;
            }
        };
        let id = cell(row, "id");
        let service = cell(row, "serviceKey");
        let duplicate_service = request.kind == SourceKind::Budget && services.contains(&service);
        if ids.contains(&id) || duplicate_service {
            totals.rejected += 1;
            reject(
                IssueCode::Duplicate,
                format!("Identificador {id} ou serviço repetido; vale a primeira linha."),
            );
            continue;
        }
        ids.insert(id.clone());
        services.insert(service.clone());
        match &unit_cost {
            Price::Declared { value } => {
                sum = decimal::add(
                    sum,
                    decimal::parse(value).map_err(|error| CoreError::invalid(error.to_string()))?,
                )
                .map_err(|error| CoreError::invalid(error.to_string()))?;
            }
            Price::Pending { .. } => {
                totals.pending_prices += 1;
                reject(
                    IssueCode::MissingPrice,
                    "Preço ausente; a linha entra com preço pendente.".into(),
                );
            }
        }
        totals.accepted += 1;
        match request.kind {
            SourceKind::Budget => budget.push(BudgetRow {
                id,
                service_key: service,
                code: cell(row, "code"),
                description: cell(row, "description"),
                unit: cell(row, "unit"),
                unit_cost,
            }),
            SourceKind::Cub => cub.push(CubRow {
                id,
                standard_project: cell(row, "standardProject"),
                construction_standard: cell(row, "constructionStandard"),
                series: cell(row, "series"),
                unit_cost,
            }),
        }
    }
    totals.declared_unit_cost_sum = sum.normalize().to_string();
    let data = match request.kind {
        SourceKind::Budget => SourceData::Budget { rows: budget },
        SourceKind::Cub => SourceData::Cub { rows: cub },
    };
    Ok(ImportPreview { data, issues, totals })
}
