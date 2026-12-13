//! Layout de página do laudo, restrito ao vocabulário dos blocos (ADR 0050, item 4).
//!
//! Puro: recebe os blocos e devolve páginas com texto, filetes e imagens já posicionados, em
//! pontos, com a origem no canto superior esquerdo. Não há hifenização, justificação nem
//! kerning. Regras de paginação:
//! - o título de seção fica na mesma página que o começo do bloco seguinte;
//! - a palavra mais larga que a coluna é quebrada entre caracteres;
//! - a tabela quebra entre páginas e repete o cabeçalho; a linha mais alta que a página quebra
//!   entre as linhas de texto das células;
//! - o rodapé de cada página mostra "página / total".

use std::mem::take;

use super::fonts::Family;
use crate::report::{
    blocks::{Block, Figure, Table},
    chart,
};

pub(crate) const PAGE_WIDTH: f32 = 595.276;
pub(crate) const PAGE_HEIGHT: f32 = 841.89;
const MARGIN: f32 = 72.0;
const CONTENT_WIDTH: f32 = PAGE_WIDTH - 2.0 * MARGIN;
const BOTTOM: f32 = PAGE_HEIGHT - MARGIN;
const BODY: f32 = 11.0;
const TITLE: f32 = 16.0;
const SUBTITLE: f32 = 12.0;
const HEADING: f32 = 12.0;
/// Corpo da linha destacada (valor do laudo legado).
const HIGHLIGHT: f32 = 13.0;
const TABLE_TEXT: f32 = 10.0;
const FOOTER_TEXT: f32 = 9.0;
const FOOTER_BASELINE: f32 = PAGE_HEIGHT - 40.0;
/// Entrelinha da Carlito (ascendente, descendente e espaço entre linhas sobre o corpo).
const LEADING: f32 = 1.22;
/// Distância do topo da linha à linha de base, em corpos.
const BASELINE: f32 = 0.86;
const PARAGRAPH_GAP: f32 = 6.0;
const CELL_PADDING: f32 = 4.0;
const MIN_COLUMN: f32 = 24.0;
/// Espessura dos filetes de borda da tabela.
pub(crate) const RULE: f32 = 0.5;
/// Lado do gráfico: o mesmo do DOCX (`chart::SIDE_EMU`), em pontos.
const FIGURE_SIDE: f32 = chart::SIDE_EMU as f32 / 12_700.0;

/// Teto de páginas de um laudo. Nenhum laudo real chega perto; passar dele é defeito do layout
/// (um laço que só abre páginas), e o layout para com erro em vez de crescer até tomar a memória.
pub(crate) const MAX_PAGES: usize = 2_000;

/// O layout passou de [`MAX_PAGES`] páginas.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct PageLimit;

/// Algo desenhado numa página.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Item {
    /// Texto numa linha só; `baseline` é a altura da linha de base.
    Text { x: f32, baseline: f32, size: f32, bold: bool, text: String },
    /// Filete de borda de tabela.
    Rule { x1: f32, y1: f32, x2: f32, y2: f32 },
    /// Imagem quadrada; `figure` indexa `Layout::figures`.
    Image { x: f32, y: f32, side: f32, figure: usize },
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Page {
    pub(crate) items: Vec<Item>,
}

pub(crate) struct Layout<'a> {
    pub(crate) pages: Vec<Page>,
    /// PNG de cada imagem, na ordem em que aparece.
    pub(crate) figures: Vec<&'a [u8]>,
}

/// Pedaço de uma linha num só peso.
#[derive(Clone, Debug, PartialEq)]
struct Span {
    text: String,
    bold: bool,
    width: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Line {
    spans: Vec<Span>,
    width: f32,
}

impl Line {
    fn push(&mut self, text: &str, bold: bool, width: f32) {
        match self.spans.last_mut() {
            Some(last) if last.bold == bold => {
                last.text.push_str(text);
                last.width += width;
            }
            _ => self.spans.push(Span { text: text.to_string(), bold, width }),
        }
        self.width += width;
    }
}

/// Tabulação vira espaço; outros controles saem, salvo a quebra de linha, que é respeitada.
fn sanitize(text: &str) -> String {
    text.chars()
        .filter(|character| *character != '\r')
        .map(|character| match character {
            '\n' => '\n',
            character if character.is_control() => ' ',
            character => character,
        })
        .collect()
}

/// Quebra trechos de pesos diferentes em linhas de até `max` pontos.
fn wrap(runs: &[(impl AsRef<str>, bool)], size: f32, max: f32, family: &Family) -> Vec<Line> {
    let mut lines = Vec::new();
    let mut line = Line::default();
    // Peso do espaço pendente entre a palavra anterior e a próxima.
    let mut space: Option<bool> = None;
    for (text, bold) in runs {
        let face = family.face(*bold);
        for (segment_index, segment) in sanitize(text.as_ref()).split('\n').enumerate() {
            if segment_index > 0 {
                lines.push(take(&mut line));
                space = None;
            }
            for (word_index, word) in segment.split(' ').enumerate() {
                if word_index > 0 {
                    space = Some(*bold);
                }
                if word.is_empty() {
                    continue;
                }
                let width = face.width(word, size);
                let space_width = match space {
                    Some(space_bold) if !line.spans.is_empty() => {
                        family.face(space_bold).width(" ", size)
                    }
                    _ => 0.0,
                };
                if !line.spans.is_empty() && line.width + space_width + width > max {
                    lines.push(take(&mut line));
                }
                if line.spans.is_empty() && width > max {
                    // Palavra mais larga que a coluna: quebra entre caracteres.
                    let mut chunk = String::new();
                    let mut chunk_width = 0.0;
                    for character in word.chars() {
                        let character_width = face.width(character.encode_utf8(&mut [0; 4]), size);
                        if !chunk.is_empty() && chunk_width + character_width > max {
                            line.push(&chunk, *bold, chunk_width);
                            lines.push(take(&mut line));
                            chunk.clear();
                            chunk_width = 0.0;
                        }
                        chunk.push(character);
                        chunk_width += character_width;
                    }
                    line.push(&chunk, *bold, chunk_width);
                } else {
                    if let Some(space_bold) = space.filter(|_| !line.spans.is_empty()) {
                        line.push(" ", space_bold, space_width);
                    }
                    line.push(word, *bold, width);
                }
                space = None;
            }
        }
    }
    if !line.spans.is_empty() || lines.is_empty() {
        lines.push(line);
    }
    lines
}

fn line_height(size: f32) -> f32 {
    size * LEADING
}

#[derive(Clone, Copy, PartialEq)]
enum Align {
    Left,
    Center,
}

/// Linha de tabela já quebrada: as linhas de texto de cada célula.
#[derive(Clone, Debug, Default)]
struct Row {
    cells: Vec<Vec<Line>>,
}

impl Row {
    fn line_count(&self) -> usize {
        self.cells.iter().map(Vec::len).max().unwrap_or(0).max(1)
    }

    fn height(&self) -> f32 {
        self.line_count() as f32 * line_height(TABLE_TEXT) + 2.0 * CELL_PADDING
    }

    /// Todo o texto da linha já foi desenhado. A altura mínima de uma linha (`line_count`) é
    /// para a borda de uma linha sem texto, e não para continuar o que já acabou.
    fn is_exhausted(&self) -> bool {
        self.cells.iter().all(Vec::is_empty)
    }

    /// As `count` primeiras linhas de texto de cada célula, e o resto.
    fn split(mut self, count: usize) -> (Row, Row) {
        let rest =
            self.cells.iter_mut().map(|lines| lines.split_off(count.min(lines.len()))).collect();
        (self, Row { cells: rest })
    }
}

struct Layouter<'f, 'a> {
    family: &'f Family,
    pages: Vec<Page>,
    items: Vec<Item>,
    y: f32,
    figures: Vec<&'a [u8]>,
}

impl<'f, 'a> Layouter<'f, 'a> {
    fn room(&self) -> f32 {
        BOTTOM - self.y
    }

    fn new_page(&mut self) -> Result<(), PageLimit> {
        if self.pages.len() >= MAX_PAGES {
            return Err(PageLimit);
        }
        self.pages.push(Page { items: take(&mut self.items) });
        self.y = MARGIN;
        Ok(())
    }

    /// A página corrente já tem conteúdo, mesmo que só linhas em branco.
    fn used(&self) -> bool {
        self.y > MARGIN
    }

    /// Começa outra página se `height` não cabe nesta e ela já tem conteúdo.
    fn ensure(&mut self, height: f32) -> Result<(), PageLimit> {
        if height > self.room() && self.used() {
            self.new_page()?;
        }
        Ok(())
    }

    fn draw_line(&mut self, line: &Line, x: f32, top: f32, size: f32) {
        let mut x = x;
        for span in &line.spans {
            self.items.push(Item::Text {
                x,
                baseline: top + size * BASELINE,
                size,
                bold: span.bold,
                text: span.text.clone(),
            });
            x += span.width;
        }
    }

    /// Põe as linhas de um texto, uma a uma, passando de página quando a próxima não cabe.
    fn place(&mut self, lines: &[Line], size: f32, align: Align) -> Result<(), PageLimit> {
        for line in lines {
            self.ensure(line_height(size))?;
            let x = match align {
                Align::Left => MARGIN,
                Align::Center => MARGIN + (CONTENT_WIDTH - line.width) / 2.0,
            };
            self.draw_line(line, x, self.y, size);
            self.y += line_height(size);
        }
        self.y += PARAGRAPH_GAP;
        Ok(())
    }

    /// O que o começo do bloco ocupa: é o que o título de seção leva consigo para a página.
    fn lead(&self, block: Option<&Block>) -> f32 {
        match block {
            None => 0.0,
            Some(Block::Table(table)) => {
                let (_, header, rows) = self.table_rows(table);
                header.as_ref().map(Row::height).unwrap_or(0.0)
                    + rows.first().map(Row::height).unwrap_or(0.0)
            }
            Some(Block::Figure(figure)) => figure_height(figure),
            // A primeira linha basta: o resto do texto pode seguir na página seguinte.
            Some(block) => Text::of(block).map(|text| line_height(text.size)).unwrap_or(0.0),
        }
    }

    /// Larguras das colunas como na tabela automática do HTML: cada coluna tem ao menos a largura
    /// da sua palavra mais longa (limitada à divisão igual da página), e o espaço que sobra vai
    /// para as colunas na proporção do texto que ainda não coube numa linha só.
    fn column_widths(&self, table: &Table, columns: usize) -> Vec<f32> {
        let fair = CONTENT_WIDTH / columns as f32;
        let padded = |width: f32| width + 2.0 * CELL_PADDING;
        let mut minimum = vec![MIN_COLUMN.min(fair); columns];
        let mut natural = minimum.clone();
        let header = table.header.iter().enumerate().map(|(column, text)| (column, text, true));
        let body = table.rows.iter().flat_map(|row| {
            row.iter()
                .enumerate()
                .map(move |(column, text)| (column, text, table.first_column_bold && column == 0))
        });
        for (column, text, bold) in header.chain(body) {
            let face = self.family.face(bold);
            let longest_word = text
                .split_whitespace()
                .map(|word| face.width(word, TABLE_TEXT))
                .fold(0.0, f32::max);
            minimum[column] = minimum[column].max(padded(longest_word).min(fair));
            natural[column] = natural[column].max(padded(face.width(text, TABLE_TEXT)));
        }
        let natural_total: f32 = natural.iter().sum();
        if natural_total <= CONTENT_WIDTH {
            return natural.iter().map(|width| CONTENT_WIDTH * width / natural_total).collect();
        }
        let spare = CONTENT_WIDTH - minimum.iter().sum::<f32>();
        let wanted: f32 = natural.iter().zip(&minimum).map(|(natural, min)| natural - min).sum();
        minimum
            .iter()
            .zip(&natural)
            .map(|(min, natural)| min + spare * (natural - min) / wanted)
            .collect()
    }

    fn row(&self, cells: &[String], widths: &[f32], bold: impl Fn(usize) -> bool) -> Row {
        Row {
            cells: cells
                .iter()
                .enumerate()
                .map(|(column, text)| {
                    wrap(
                        &[(text, bold(column))],
                        TABLE_TEXT,
                        widths[column] - 2.0 * CELL_PADDING,
                        self.family,
                    )
                })
                .collect(),
        }
    }

    fn table_rows(&self, table: &Table) -> (Vec<f32>, Option<Row>, Vec<Row>) {
        let columns =
            table.rows.iter().map(Vec::len).chain([table.header.len()]).max().unwrap_or(0);
        if columns == 0 {
            return (Vec::new(), None, Vec::new());
        }
        let widths = self.column_widths(table, columns);
        let header = (!table.header.is_empty()).then(|| self.row(&table.header, &widths, |_| true));
        let rows = table
            .rows
            .iter()
            .map(|cells| self.row(cells, &widths, |column| table.first_column_bold && column == 0))
            .collect();
        (widths, header, rows)
    }

    fn draw_row(&mut self, row: &Row, widths: &[f32]) {
        let top = self.y;
        let height = row.height();
        let right = MARGIN + widths.iter().sum::<f32>();
        let mut x = MARGIN;
        for (column, width) in widths.iter().enumerate() {
            let lines = row.cells.get(column).map(Vec::as_slice).unwrap_or_default();
            for (index, line) in lines.iter().enumerate() {
                let line_top = top + CELL_PADDING + index as f32 * line_height(TABLE_TEXT);
                self.draw_line(line, x + CELL_PADDING, line_top, TABLE_TEXT);
            }
            self.items.push(Item::Rule { x1: x, y1: top, x2: x, y2: top + height });
            x += width;
        }
        self.items.push(Item::Rule { x1: right, y1: top, x2: right, y2: top + height });
        self.items.push(Item::Rule { x1: MARGIN, y1: top, x2: right, y2: top });
        self.items.push(Item::Rule { x1: MARGIN, y1: top + height, x2: right, y2: top + height });
        self.y += height;
    }

    /// Termina sempre: cada volta do laço desenha a linha, desenha ao menos uma linha de texto
    /// dela, ou abre uma página nova, que só tem o cabeçalho e por isso recebe texto na volta
    /// seguinte.
    fn table(&mut self, table: &Table) -> Result<(), PageLimit> {
        let (widths, header, rows) = self.table_rows(table);
        if widths.is_empty() {
            return Ok(());
        }
        let header_height = header.as_ref().map(Row::height).unwrap_or(0.0);
        self.ensure(header_height + rows.first().map(Row::height).unwrap_or(0.0))?;
        let start_page = |layouter: &mut Self, header: &Option<Row>| {
            if let Some(header) = header {
                layouter.draw_row(header, &widths);
            }
        };
        start_page(self, &header);
        // Altura útil de uma página nova, já com o cabeçalho repetido.
        let full_page = BOTTOM - MARGIN - header_height;
        for mut row in rows {
            loop {
                if row.height() <= self.room() + 1e-3 {
                    self.draw_row(&row, &widths);
                    break;
                }
                let fits = ((self.room() - 2.0 * CELL_PADDING) / line_height(TABLE_TEXT)).floor();
                // Página que só tem o cabeçalho: trocar de página não abriria espaço.
                let fresh = self.y <= MARGIN + header_height + 1e-3;
                if !fresh && (row.height() <= full_page || fits < 1.0) {
                    // Cabe inteira numa página nova, ou aqui não cabe linha nenhuma.
                    self.new_page()?;
                    start_page(self, &header);
                    continue;
                }
                // Mais alta que uma página: o que cabe aqui (ao menos uma linha de texto, mesmo
                // que o cabeçalho tome a página), e o resto continua adiante.
                let (head, rest) = row.split((fits as usize).max(1));
                self.draw_row(&head, &widths);
                if rest.is_exhausted() {
                    break;
                }
                row = rest;
            }
        }
        self.y += PARAGRAPH_GAP;
        Ok(())
    }

    fn figure(&mut self, figure: &'a Figure) -> Result<(), PageLimit> {
        // A imagem não fica separada da primeira linha da sua legenda.
        self.ensure(figure_height(figure))?;
        self.items.push(Item::Image {
            x: MARGIN + (CONTENT_WIDTH - FIGURE_SIDE) / 2.0,
            y: self.y,
            side: FIGURE_SIDE,
            figure: self.figures.len(),
        });
        self.figures.push(&figure.png);
        self.y += FIGURE_SIDE + PARAGRAPH_GAP;
        if let Some(caption) = &figure.caption {
            let lines = wrap(&[(caption, false)], BODY, CONTENT_WIDTH, self.family);
            self.place(&lines, BODY, Align::Center)?;
        }
        Ok(())
    }

    fn footer(&mut self) {
        let total = self.pages.len();
        for (index, page) in self.pages.iter_mut().enumerate() {
            let text = format!("{} / {total}", index + 1);
            let width = self.family.regular.width(&text, FOOTER_TEXT);
            page.items.push(Item::Text {
                x: (PAGE_WIDTH - width) / 2.0,
                baseline: FOOTER_BASELINE,
                size: FOOTER_TEXT,
                bold: false,
                text,
            });
        }
    }
}

/// A imagem e a primeira linha da legenda, que andam juntas.
fn figure_height(figure: &Figure) -> f32 {
    let caption = if figure.caption.is_some() { line_height(BODY) } else { 0.0 };
    FIGURE_SIDE + PARAGRAPH_GAP + caption
}

/// Bloco de texto: trechos com o seu peso (`true` é negrito), corpo e alinhamento.
struct Text {
    runs: Vec<(String, bool)>,
    size: f32,
    align: Align,
}

impl Text {
    /// O bloco como texto; tabela e figura têm layout próprio e ficam de fora.
    fn of(block: &Block) -> Option<Text> {
        let single = |text: &String, bold, size, align| {
            Some(Text { runs: vec![(text.clone(), bold)], size, align })
        };
        match block {
            Block::Title(text) => single(text, true, TITLE, Align::Center),
            Block::Subtitle(text) => single(text, false, SUBTITLE, Align::Center),
            Block::Field { label, value, emphasis } => Some(Text {
                runs: vec![(format!("{label}: "), true), (value.clone(), *emphasis)],
                size: if *emphasis { HIGHLIGHT } else { BODY },
                align: Align::Left,
            }),
            Block::Highlight(text) => single(text, true, HIGHLIGHT, Align::Left),
            Block::Heading(text) => single(text, true, HEADING, Align::Left),
            Block::BoldParagraph(text) => single(text, true, BODY, Align::Left),
            Block::Paragraph(text) => single(text, false, BODY, Align::Left),
            Block::Table(_) | Block::Figure(_) => None,
        }
    }

    fn lines(&self, family: &Family) -> Vec<Line> {
        wrap(&self.runs, self.size, CONTENT_WIDTH, family)
    }
}

/// Distribui os blocos em páginas A4 com margens de 72 pt.
pub(crate) fn layout<'a>(blocks: &'a [Block], family: &Family) -> Result<Layout<'a>, PageLimit> {
    let mut layouter =
        Layouter { family, pages: Vec::new(), items: Vec::new(), y: MARGIN, figures: Vec::new() };
    for (index, block) in blocks.iter().enumerate() {
        match (block, Text::of(block)) {
            (Block::Table(table), _) => layouter.table(table)?,
            (Block::Figure(figure), _) => layouter.figure(figure)?,
            (_, Some(text)) => {
                let lines = text.lines(family);
                if matches!(block, Block::Heading(_)) {
                    // O título de seção só fica onde também cabe o começo do bloco seguinte.
                    let own = lines.len() as f32 * line_height(text.size) + PARAGRAPH_GAP;
                    let lead = layouter.lead(blocks.get(index + 1));
                    layouter.ensure(own + lead)?;
                }
                layouter.place(&lines, text.size, text.align)?;
            }
            (_, None) => {}
        }
    }
    if layouter.used() || layouter.pages.is_empty() {
        layouter.new_page()?;
    }
    layouter.footer();
    Ok(Layout { pages: layouter.pages, figures: layouter.figures })
}
