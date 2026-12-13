//! PDF/A-2b do laudo, renderizado da mesma `ReportAssembly` selada que gera o DOCX (ADR 0050).
//!
//! Puro e determinístico: sem IO, sem relógio e sem fontes do sistema. O identificador do
//! documento deriva do hash da montagem e a data dos metadados é a da montagem, então a mesma
//! montagem dá os mesmos bytes. O validador PDF/A-2b do krilla fica ligado: o que violaria a
//! norma é recusado como erro do motor, e nunca sai um PDF fora dela.

mod fonts;
mod layout;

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
use sha2::{Digest, Sha256};

use super::{content::compose, models::ReportAssembly};
use crate::EngineError;
use layout::{Item, Layout, PAGE_HEIGHT, PAGE_WIDTH};

/// Versão do layout do PDF. Muda quando os mesmos blocos passam a dar outros bytes; o núcleo a
/// registra junto de cada PDF gerado.
pub const PDF_LAYOUT_VERSION: &str = "1";

/// Renderiza o laudo em PDF/A-2b.
pub fn render_pdf(assembly: &ReportAssembly) -> Result<Vec<u8>, EngineError> {
    let blocks = compose(assembly);
    let layout = layout::layout(&blocks, fonts::family());
    encode(&layout, &metadata(assembly)?, false)
}

/// Data da montagem (`prepared_at`, AAAA-MM-DD no começo) como data dos metadados.
fn assembly_date(prepared_at: &str) -> Result<DateTime, EngineError> {
    let invalid = || {
        EngineError::Domain(format!(
            "Data da montagem inválida para os metadados do PDF: {prepared_at}"
        ))
    };
    let date = prepared_at.get(..10).ok_or_else(invalid)?;
    let mut parts = date.split('-');
    let mut next = || parts.next().ok_or_else(invalid);
    let year: u16 = next()?.parse().map_err(|_| invalid())?;
    let month: u8 = next()?.parse().map_err(|_| invalid())?;
    let day: u8 = next()?.parse().map_err(|_| invalid())?;
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return Err(invalid());
    }
    Ok(DateTime::new(year).month(month).day(day).hour(0).minute(0).second(0).utc_offset_hour(0))
}

fn metadata(assembly: &ReportAssembly) -> Result<Metadata, EngineError> {
    let payload = serde_json::to_vec(&assembly.raw_payload)
        .map_err(|error| EngineError::Json(error.to_string()))?;
    let digest: String =
        Sha256::digest(&payload).iter().map(|byte| format!("{byte:02x}")).collect();
    Ok(Metadata::new()
        .title(assembly.title.clone())
        .language("pt-BR".to_string())
        .creator(format!("AIMOB, layout do PDF {PDF_LAYOUT_VERSION}"))
        .document_id(digest)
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
