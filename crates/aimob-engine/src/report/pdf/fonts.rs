//! Carlito regular e negrito embutidas no binário (SIL OFL 1.1; origem e SHA-256 em
//! `assets/fonts/carlito/SOURCE.md`). Nenhuma fonte do sistema entra no PDF.
//!
//! A largura do texto é a soma dos avanços da fonte, sem kerning nem ligaduras (ADR 0050): a
//! medida do layout e os glifos desenhados saem da mesma tabela.

use std::sync::OnceLock;

use skrifa::{
    GlyphId, MetadataProvider,
    instance::{LocationRef, Size},
    metrics::GlyphMetrics,
    raw::FontRef,
};

const REGULAR: &[u8] = include_bytes!("../../../assets/fonts/carlito/Carlito-Regular.ttf");
const BOLD: &[u8] = include_bytes!("../../../assets/fonts/carlito/Carlito-Bold.ttf");

/// Glifo desenhado no lugar de um caractere que a fonte não tem. O texto extraído continua
/// sendo o caractere original, porque o mapeamento para Unicode segue o texto.
const REPLACEMENT: char = '?';

/// Uma face da família, com a tabela de caracteres e os avanços prontos.
pub(crate) struct Face {
    pub(crate) data: &'static [u8],
    charmap: skrifa::charmap::Charmap<'static>,
    metrics: GlyphMetrics<'static>,
    units_per_em: f32,
}

impl Face {
    fn load(data: &'static [u8]) -> Face {
        // Os bytes são as fontes do repositório, conferidas por teste: falhar aqui é defeito de build.
        let font = FontRef::new(data).expect("fonte embutida legível");
        Face {
            data,
            charmap: font.charmap(),
            metrics: font.glyph_metrics(Size::unscaled(), LocationRef::default()),
            units_per_em: f32::from(
                font.metrics(Size::unscaled(), LocationRef::default()).units_per_em,
            ),
        }
    }

    /// Glifo do caractere, ou o de substituição quando a fonte não o tem.
    pub(crate) fn glyph(&self, character: char) -> GlyphId {
        self.charmap
            .map(character)
            .or_else(|| self.charmap.map(REPLACEMENT))
            .unwrap_or(GlyphId::NOTDEF)
    }

    /// Avanço do glifo em unidades do corpo (multiplique pelo tamanho em pontos).
    pub(crate) fn advance(&self, glyph: GlyphId) -> f32 {
        self.metrics.advance_width(glyph).unwrap_or(0.0) / self.units_per_em
    }

    /// Largura do texto, em pontos, no tamanho dado.
    pub(crate) fn width(&self, text: &str, size: f32) -> f32 {
        text.chars().map(|character| self.advance(self.glyph(character))).sum::<f32>() * size
    }
}

pub(crate) struct Family {
    pub(crate) regular: Face,
    pub(crate) bold: Face,
}

impl Family {
    pub(crate) fn face(&self, bold: bool) -> &Face {
        if bold { &self.bold } else { &self.regular }
    }
}

/// A família carregada uma vez por processo; é só leitura dos bytes embutidos.
pub(crate) fn family() -> &'static Family {
    static FAMILY: OnceLock<Family> = OnceLock::new();
    FAMILY.get_or_init(|| Family { regular: Face::load(REGULAR), bold: Face::load(BOLD) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn carlito_cobre_o_portugues_e_os_simbolos_do_laudo() {
        let family = family();
        for face in [&family.regular, &family.bold] {
            for character in "ÁÀÂÃÉÊÍÓÔÕÚÇáàâãéêíóôõúüç²×—–·±≤≥°ºª€§“”‘’…".chars()
            {
                assert_ne!(face.glyph(character), face.glyph('\u{E000}'), "{character}");
            }
        }
    }

    #[test]
    fn fontes_embutidas_sao_as_registradas_em_source_md() {
        use sha2::{Digest, Sha256};
        let source = include_str!("../../../assets/fonts/carlito/SOURCE.md");
        for bytes in [REGULAR, BOLD] {
            let digest: String =
                Sha256::digest(bytes).iter().map(|byte| format!("{byte:02x}")).collect();
            assert!(source.contains(&digest), "SHA-256 {digest} fora de SOURCE.md");
        }
    }

    #[test]
    fn negrito_e_mais_largo_e_a_largura_escala_com_o_corpo() {
        let family = family();
        let regular = family.regular.width("Laudo de avaliação", 11.0);
        assert!(family.bold.width("Laudo de avaliação", 11.0) > regular);
        assert!((family.regular.width("Laudo de avaliação", 22.0) - 2.0 * regular).abs() < 1e-3);
    }
}
