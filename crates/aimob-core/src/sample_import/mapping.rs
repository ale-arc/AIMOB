//! Column mapping: which spreadsheet column feeds which destination, with the declared unit.
//!
//! Version 1 (legacy) matches headers to variable keys or labels. Version 2 receives one
//! destination per column; matching by key or label is then only the web's initial suggestion.
use crate::{
    CoreError, Result,
    domain::{Document, Variable},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Mapping version that carries one destination per column.
pub const PER_COLUMN: u8 = 2;

fn legacy_version() -> u8 {
    1
}

fn is_legacy(version: &u8) -> bool {
    *version == 1
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Mapping {
    #[serde(default = "legacy_version", skip_serializing_if = "is_legacy")]
    pub version: u8,
    /// Version 1 only; version 2 maps the identifier in `columns`.
    #[serde(default)]
    pub id_column: String,
    pub state_column: Option<String>,
    pub justification_column: Option<String>,
    pub state_encoding: StateEncoding,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub columns: Vec<ColumnMapping>,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum StateEncoding {
    Canonical,
    Asterisk,
}

/// Destination of one column; `unit` is declared only for numeric variables.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ColumnMapping {
    pub column: String,
    pub target: Target,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Target {
    Variable { key: String },
    Id,
    State,
    Justification,
    Metadata { field: MetadataField },
    Ignore,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum MetadataField {
    Source,
    CollectedAt,
    DataNature,
    Address,
}

impl Target {
    fn describe(&self) -> String {
        match self {
            Self::Variable { key } => format!("variável {key}"),
            Self::Id => "identificador".into(),
            Self::State => "estado".into(),
            Self::Justification => "justificativa".into(),
            Self::Metadata { field } => format!("metadado {}", field.header()),
            Self::Ignore => "ignorar".into(),
        }
    }
}

impl MetadataField {
    const ALL: [Self; 3] = [Self::Source, Self::CollectedAt, Self::DataNature];

    /// Header read by the legacy mapping, which never read the address.
    fn header(self) -> &'static str {
        match self {
            Self::Source => "source",
            Self::CollectedAt => "collectedAt",
            Self::DataNature => "dataNature",
            Self::Address => "address",
        }
    }
}

/// Column indexes resolved against the headers of the imported table.
pub(super) struct Columns<'a> {
    pub id: usize,
    pub state: Option<usize>,
    pub justification: Option<usize>,
    pub variables: Vec<(usize, &'a Variable)>,
    pub metadata: BTreeMap<MetadataField, usize>,
    /// Blocking issues of declared units; resolved by correcting the mapping.
    pub unit_issues: Vec<String>,
}

pub(super) fn resolve<'a>(
    document: &'a Document,
    mapping: &Mapping,
    headers: &[String],
) -> Result<Columns<'a>> {
    match mapping.version {
        1 if mapping.columns.is_empty() => legacy(document, mapping, headers),
        PER_COLUMN
            if mapping.id_column.is_empty()
                && mapping.state_column.is_none()
                && mapping.justification_column.is_none() =>
        {
            per_column(document, mapping, headers)
        }
        1 | PER_COLUMN => Err(CoreError::invalid(
            "Mapeamento ambíguo: use as colunas nomeadas (versão 1) ou o destino por coluna (versão 2).",
        )),
        other => Err(CoreError::invalid(format!("Versão de mapeamento desconhecida: {other}."))),
    }
}

fn variables(document: &Document) -> impl Iterator<Item = &Variable> {
    std::iter::once(&document.dependent).chain(&document.variables)
}

/// Dependent and selected independent variables that the table must supply.
fn required(document: &Document) -> Result<Vec<&Variable>> {
    std::iter::once(&document.dependent.key)
        .chain(&document.independent_variables)
        .map(|key| {
            variables(document)
                .find(|variable| &variable.key == key)
                .ok_or_else(|| CoreError::invalid("Variável não declarada."))
        })
        .filter(|variable| variable.as_ref().map_or(true, |variable| variable.derivation.is_none()))
        .collect()
}

fn legacy<'a>(
    document: &'a Document,
    mapping: &Mapping,
    headers: &[String],
) -> Result<Columns<'a>> {
    let column = |name: &str| {
        headers
            .iter()
            .position(|header| header == name)
            .ok_or_else(|| CoreError::invalid(format!("Coluna obrigatória ausente: {name}")))
    };
    let id = column(&mapping.id_column)?;
    let state = mapping.state_column.as_deref().map(column).transpose()?;
    let justification = mapping.justification_column.as_deref().map(column).transpose()?;
    if state.is_none()
        && headers.iter().any(|header| matches!(header.as_str(), "excluded" | "estado" | "status"))
    {
        return Err(CoreError::invalid(
            "Configure explicitamente a coluna de estado e sua codificação.",
        ));
    }
    let matches = |variable: &Variable| {
        headers.iter().position(|header| header == &variable.key || header == &variable.label)
    };
    for variable in required(document)? {
        if matches(variable).is_none() {
            return Err(CoreError::invalid(format!(
                "Coluna obrigatória ausente: {}",
                variable.key
            )));
        }
    }
    // Derived columns are recomputed by the core.
    let variables = variables(document)
        .filter(|variable| variable.derivation.is_none())
        .filter_map(|variable| matches(variable).map(|index| (index, variable)))
        .collect();
    let metadata = MetadataField::ALL
        .into_iter()
        .filter_map(|field| {
            headers.iter().position(|header| header == field.header()).map(|index| (field, index))
        })
        .collect();
    Ok(Columns { id, state, justification, variables, metadata, unit_issues: Vec::new() })
}

fn per_column<'a>(
    document: &'a Document,
    mapping: &Mapping,
    headers: &[String],
) -> Result<Columns<'a>> {
    let mut by_column = BTreeMap::new();
    for entry in &mapping.columns {
        if !headers.contains(&entry.column) {
            return Err(CoreError::invalid(format!(
                "Coluna do mapeamento ausente na planilha: {}",
                entry.column
            )));
        }
        if by_column.insert(entry.column.as_str(), entry).is_some() {
            return Err(CoreError::invalid(format!(
                "Coluna mapeada mais de uma vez: {}",
                entry.column
            )));
        }
    }
    let mut columns = Columns {
        id: usize::MAX,
        state: None,
        justification: None,
        variables: Vec::new(),
        metadata: BTreeMap::new(),
        unit_issues: Vec::new(),
    };
    let mut destinations: BTreeMap<String, &str> = BTreeMap::new();
    for (index, header) in headers.iter().enumerate() {
        let entry = by_column.get(header.as_str()).ok_or_else(|| {
            CoreError::invalid(format!("Coluna sem destino no mapeamento: {header}"))
        })?;
        if entry.target != Target::Ignore
            && let Some(previous) = destinations.insert(entry.target.describe(), header)
        {
            return Err(CoreError::invalid(format!(
                "Destino duplicado: as colunas {previous} e {header} apontam para {}.",
                entry.target.describe()
            )));
        }
        let numeric = match &entry.target {
            Target::Variable { key } => {
                let variable =
                    variables(document).find(|variable| &variable.key == key).ok_or_else(|| {
                        CoreError::invalid(format!(
                            "Coluna {header}: a variável {key} não existe no caso."
                        ))
                    })?;
                if variable.derivation.is_some() {
                    return Err(CoreError::invalid(format!(
                        "Coluna {header}: a variável {key} é derivada e é recalculada pelo núcleo."
                    )));
                }
                columns.variables.push((index, variable));
                (variable.representation != "text").then_some(variable)
            }
            Target::Id => {
                columns.id = index;
                None
            }
            Target::State => {
                columns.state = Some(index);
                None
            }
            Target::Justification => {
                columns.justification = Some(index);
                None
            }
            Target::Metadata { field } => {
                columns.metadata.insert(*field, index);
                None
            }
            Target::Ignore => None,
        };
        match (numeric, &entry.unit) {
            (Some(variable), unit) => {
                columns.unit_issues.extend(unit_issues(header, variable, unit))
            }
            (None, Some(_)) => {
                return Err(CoreError::invalid(format!(
                    "Coluna {header}: unidade só se declara para variável numérica."
                )));
            }
            (None, None) => {}
        }
    }
    if columns.id == usize::MAX {
        return Err(CoreError::invalid("Mapeie uma coluna como identificador do elemento."));
    }
    for variable in required(document)? {
        if !columns.variables.iter().any(|(_, mapped)| mapped.key == variable.key) {
            return Err(CoreError::invalid(format!(
                "Variável obrigatória sem coluna: {}",
                variable.key
            )));
        }
    }
    Ok(columns)
}

/// Declared unit against the variable and against a unit written in the header, as `Área (ha)`.
/// There is no automatic conversion: a divergence blocks until the mapping is corrected.
fn unit_issues(header: &str, variable: &Variable, declared: &Option<String>) -> Vec<String> {
    let declared = declared.as_deref().unwrap_or(&variable.unit);
    let mut issues = Vec::new();
    if normalized_unit(declared) != normalized_unit(&variable.unit) {
        issues.push(format!(
            "Unidade divergente na coluna {header}: declarada {declared}, a variável {} está em {}. \
             Corrija o mapeamento; não há conversão automática.",
            variable.key, variable.unit
        ));
    }
    if let Some(written) = header_unit(header)
        && normalized_unit(written) != normalized_unit(declared)
    {
        issues.push(format!(
            "Unidade do cabeçalho divergente na coluna {header}: o cabeçalho indica {written}, \
             o mapeamento declara {declared}."
        ));
    }
    issues
}

/// Unit written as the last parenthesis of the header. Text with spaces, as `(1 a 3)`, is a
/// note, not a unit, so it never creates an issue that no mapping could resolve.
fn header_unit(header: &str) -> Option<&str> {
    let inner = header.trim().strip_suffix(')')?;
    let unit = inner[inner.rfind('(')? + 1..].trim();
    (!unit.is_empty() && !unit.contains(char::is_whitespace) && unit.chars().count() <= 12)
        .then_some(unit)
}

fn normalized_unit(unit: &str) -> String {
    unit.chars()
        .filter(|ch| !ch.is_whitespace() && *ch != '^')
        .map(|ch| match ch {
            '²' => '2',
            '³' => '3',
            other => other,
        })
        .flat_map(char::to_lowercase)
        .collect()
}

impl Mapping {
    /// The mapping as recorded in the revision: every numeric column carries its effective unit.
    pub(super) fn with_effective_units(&self, document: &Document) -> Self {
        let mut mapping = self.clone();
        for entry in &mut mapping.columns {
            if let Target::Variable { key } = &entry.target
                && entry.unit.is_none()
                && let Some(variable) = variables(document)
                    .find(|variable| &variable.key == key && variable.representation != "text")
            {
                entry.unit = Some(variable.unit.clone());
            }
        }
        mapping
    }
}
