//! Detection of the converters and the PDF/A validator installed on this machine.

use super::{ConverterDetector, LibreOffice, PdfConverter, PdfaValidator, VeraPdf, Word};

/// Microsoft Word first (it renders its own format), then LibreOffice; veraPDF as the PDF/A
/// validator. Detection only reads the registry and the filesystem and asks for versions; it
/// installs and downloads nothing.
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemConverters;

impl ConverterDetector for SystemConverters {
    fn detect(&self) -> Vec<Box<dyn PdfConverter>> {
        let word = Word::detect().map(|c| Box::new(c) as Box<dyn PdfConverter>);
        let libreoffice = LibreOffice::detect().map(|c| Box::new(c) as Box<dyn PdfConverter>);
        word.into_iter().chain(libreoffice).collect()
    }

    fn detect_validator(&self) -> Option<Box<dyn PdfaValidator>> {
        VeraPdf::detect().map(|v| Box::new(v) as Box<dyn PdfaValidator>)
    }
}
