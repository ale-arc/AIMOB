//! PDF/A-2b do laudo, renderizado da mesma `ReportAssembly` selada que gera o DOCX (ADR 0050).
//!
//! Puro e determinístico: sem IO, sem relógio e sem fontes do sistema. O identificador do
//! documento deriva do hash da montagem e a data dos metadados é a da montagem, então a mesma
//! montagem dá os mesmos bytes. O validador PDF/A-2b do krilla fica ligado: o que violaria a
//! norma é recusado como erro do motor, e nunca sai um PDF fora dela.

mod fonts;
mod layout;

use crate::canonical::canonical_hash;
use krilla::{
    Document, SerializeSettings,
    configure::{Archival, ConfigurationBuilder},
    geom::{PathBuilder, Point, Size},
    image::Image,
    metadata::{DateTime, Metadata},
    page::PageSettings,
    paint::Stroke,
    text::{Font, GlyphId, KrillaGlyph},
};

use super::{content::compose, models::ReportAssembly};
use crate::EngineError;
use layout::{Item, Layout, PAGE_HEIGHT, PAGE_WIDTH};

/// Versão do layout do PDF. Muda quando os mesmos blocos passam a dar outros bytes; o núcleo a
/// registra junto de cada PDF gerado.
pub const PDF_LAYOUT_VERSION: &str = "1";

/// Renderiza o laudo em PDF/A-2b.
pub fn render_pdf(assembly: &ReportAssembly) -> Result<Vec<u8>, EngineError> {
    let blocks = compose(assembly);
    let layout = layout::layout(&blocks, fonts::family()).map_err(|_| {
        EngineError::Domain(format!(
            "O PDF do laudo passaria de {} páginas; a geração foi interrompida.",
            layout::MAX_PAGES
        ))
    })?;
    encode(&layout, &metadata(assembly)?, false)
}

/// Data da montagem (`prepared_at`) como data dos metadados: `AAAA-MM-DD`, ou o instante RFC 3339
/// inteiro (`AAAA-MM-DDTHH:MM:SS[.fração](Z|±HH:MM)`), com hora e fuso. A fração de segundo não
/// cabe na data do PDF e sai.
fn assembly_date(prepared_at: &str) -> Result<DateTime, EngineError> {
    let invalid = || {
        EngineError::Domain(format!(
            "Data da montagem inválida para os metadados do PDF: {prepared_at}"
        ))
    };
    let number = |range: std::ops::Range<usize>| -> Result<u16, EngineError> {
        let digits = prepared_at.get(range).ok_or_else(invalid)?;
        if !digits.bytes().all(|byte| byte.is_ascii_digit()) {
            return Err(invalid());
        }
        digits.parse().map_err(|_| invalid())
    };
    let separator = |at: usize, expected: u8| prepared_at.as_bytes().get(at) == Some(&expected);
    if !separator(4, b'-') || !separator(7, b'-') {
        return Err(invalid());
    }
    let (year, month, day) = (number(0..4)?, number(5..7)?, number(8..10)?);
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days_in_month = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return Err(invalid()),
    };
    if !(1..=days_in_month).contains(&day) {
        return Err(invalid());
    }
    let date = DateTime::new(year).month(month as u8).day(day as u8);
    if prepared_at.len() == 10 {
        return Ok(date);
    }
    if !separator(10, b'T') || !separator(13, b':') || !separator(16, b':') {
        return Err(invalid());
    }
    let (hour, minute, second) = (number(11..13)?, number(14..16)?, number(17..19)?);
    if hour > 23 || minute > 59 || second > 59 {
        return Err(invalid());
    }
    let mut zone = &prepared_at[19..];
    if let Some(fraction) = zone.strip_prefix('.') {
        let digits = fraction.bytes().take_while(u8::is_ascii_digit).count();
        if digits == 0 {
            return Err(invalid());
        }
        zone = &fraction[digits..];
    }
    let (offset_hour, offset_minute): (i8, u8) = match zone.as_bytes() {
        [b'Z'] => (0, 0),
        [sign @ (b'+' | b'-'), h1, h2, b':', m1, m2]
            if [h1, h2, m1, m2].iter().all(|byte| byte.is_ascii_digit()) =>
        {
            let hours = ((h1 - b'0') * 10 + (h2 - b'0')) as i8;
            let minutes = (m1 - b'0') * 10 + (m2 - b'0');
            if hours > 23 || minutes > 59 {
                return Err(invalid());
            }
            (if *sign == b'-' { -hours } else { hours }, minutes)
        }
        _ => return Err(invalid()),
    };
    Ok(date
        .hour(hour as u8)
        .minute(minute as u8)
        .second(second as u8)
        .utc_offset_hour(offset_hour)
        .utc_offset_minute(offset_minute))
}

fn metadata(assembly: &ReportAssembly) -> Result<Metadata, EngineError> {
    // O mesmo hash canônico que o núcleo grava como `assembly_hash` do laudo.
    let assembly_hash =
        canonical_hash(&assembly.raw_payload).map_err(EngineError::Canonicalization)?;
    Ok(Metadata::new()
        .title(assembly.title.clone())
        .language("pt-BR".to_string())
        .creator(format!("AIMOB, layout do PDF {PDF_LAYOUT_VERSION}"))
        .document_id(assembly_hash)
        .creation_date(assembly_date(&assembly.prepared_at)?))
}

fn pdf_error(error: impl std::fmt::Debug) -> EngineError {
    EngineError::Domain(format!("PDF/A-2b recusado na geração: {error:?}"))
}

/// Desenha as páginas. `interpolate` existe só para provar, em teste, que o validador recusa
/// imagem com interpolação; a renderização do laudo passa sempre `false`.
fn encode(layout: &Layout, metadata: &Metadata, interpolate: bool) -> Result<Vec<u8>, EngineError> {
    let configuration = ConfigurationBuilder::new()
        .with_archival_validator(Archival::A2_B)
        .finish()
        .map_err(pdf_error)?;
    let mut document = Document::new_with(SerializeSettings {
        configuration,
        enable_tagging: false,
        ..SerializeSettings::default()
    });
    document.set_metadata(metadata.clone());
    let family = fonts::family();
    let regular = Font::new(family.regular.data.into(), 0).ok_or_else(|| pdf_error("fonte"))?;
    let bold = Font::new(family.bold.data.into(), 0).ok_or_else(|| pdf_error("fonte"))?;
    let images = layout
        .figures
        .iter()
        .map(|png| Image::from_png(png.to_vec().into(), interpolate).map_err(pdf_error))
        .collect::<Result<Vec<_>, _>>()?;
    let page_size =
        PageSettings::from_wh(PAGE_WIDTH, PAGE_HEIGHT).ok_or_else(|| pdf_error("página"))?;
    for page_layout in &layout.pages {
        let mut page = document.start_page_with(page_size.clone());
        let mut surface = page.surface();
        for item in &page_layout.items {
            match item {
                Item::Text { x, baseline, size, bold: is_bold, text } => {
                    let face = family.face(*is_bold);
                    let glyphs: Vec<KrillaGlyph> = text
                        .char_indices()
                        .map(|(start, character)| {
                            let glyph = face.glyph(character);
                            KrillaGlyph::new(
                                GlyphId::new(glyph.to_u32()),
                                face.advance(glyph),
                                0.0,
                                0.0,
                                0.0,
                                start..start + character.len_utf8(),
                                None,
                            )
                        })
                        .collect();
                    let font = if *is_bold { bold.clone() } else { regular.clone() };
                    surface.draw_glyphs(
                        Point::from_xy(*x, *baseline),
                        &glyphs,
                        font,
                        text,
                        *size,
                        false,
                    );
                }
                Item::Rule { x1, y1, x2, y2 } => {
                    let mut builder = PathBuilder::new();
                    builder.move_to(*x1, *y1);
                    builder.line_to(*x2, *y2);
                    if let Some(path) = builder.finish() {
                        surface.set_fill(None);
                        surface
                            .set_stroke(Some(Stroke { width: layout::RULE, ..Stroke::default() }));
                        surface.draw_path(&path);
                        surface.set_stroke(None);
                        surface.set_fill(Some(Default::default()));
                    }
                }
                Item::Image { x, y, side, figure } => {
                    let size = Size::from_wh(*side, *side).ok_or_else(|| pdf_error("imagem"))?;
                    surface.push_transform(&krilla::geom::Transform::from_translate(*x, *y));
                    surface.draw_image(images[*figure].clone(), size);
                    surface.pop();
                }
            }
        }
        surface.finish();
        page.finish();
    }
    document.finish().map_err(pdf_error)
}

#[cfg(test)]
mod tests;
