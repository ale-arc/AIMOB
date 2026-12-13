//! Vocabulário do conteúdo do laudo: os blocos que a montagem produz e que o DOCX e o PDF
//! renderizam (ADR 0050). Os dois documentos levam o mesmo conteúdo, na mesma ordem; cada
//! renderizador só decide a aparência.

/// Um bloco do corpo do laudo, na ordem em que aparece.
#[derive(Clone, Debug, PartialEq)]
pub enum Block {
    /// Título do laudo, centralizado.
    Title(String),
    /// Modalidade do laudo, logo abaixo do título.
    Subtitle(String),
    /// Campo rotulado: rótulo em negrito seguido do valor. `emphasis` destaca o par inteiro.
    Field {
        label: String,
        value: String,
        emphasis: bool,
    },
    /// Linha inteira destacada (negrito e corpo maior), sem rótulo separado.
    Highlight(String),
    /// Título de seção; fica na mesma página que o bloco seguinte.
    Heading(String),
    /// Parágrafo em negrito.
    BoldParagraph(String),
    Paragraph(String),
    Table(Table),
    Figure(Figure),
}

/// Tabela com borda. Sem cabeçalho, `header` fica vazio.
#[derive(Clone, Debug, PartialEq)]
pub struct Table {
    pub header: Vec<String>,
    pub rows: Vec<Vec<String>>,
    /// A primeira coluna de cada linha sai em negrito, como rótulo da linha.
    pub first_column_bold: bool,
}

/// Gráfico PNG gerado por `report::chart`, com a descrição e a legenda opcional.
#[derive(Clone, Debug, PartialEq)]
pub struct Figure {
    pub png: Vec<u8>,
    pub description: String,
    pub caption: Option<String>,
}

/// Acrescenta um parágrafo simples.
pub(super) fn paragraph(blocks: &mut Vec<Block>, text: &str) {
    blocks.push(Block::Paragraph(text.to_string()));
}

impl Block {
    /// Todo texto que o bloco leva ao leitor, na ordem de leitura.
    pub fn texts(&self) -> Vec<String> {
        match self {
            Block::Title(text)
            | Block::Subtitle(text)
            | Block::Highlight(text)
            | Block::Heading(text)
            | Block::BoldParagraph(text)
            | Block::Paragraph(text) => vec![text.clone()],
            Block::Field { label, value, .. } => vec![format!("{label}: {value}")],
            Block::Table(table) => {
                table.header.iter().chain(table.rows.iter().flatten()).cloned().collect()
            }
            Block::Figure(figure) => figure.caption.iter().cloned().collect(),
        }
    }
}
