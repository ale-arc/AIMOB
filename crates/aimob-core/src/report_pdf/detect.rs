//! Detection of the converters installed on this machine.

use super::{ConverterDetector, LibreOffice, PdfConverter, Word};

/// Microsoft Word first (it renders its own format), then LibreOffice. Detection only reads the
/// registry and the filesystem and asks for versions; it installs and downloads nothing.
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemConverters;

impl ConverterDetector for SystemConverters {
    fn detect(&self) -> Vec<Box<dyn PdfConverter>> {
        let word = Word::detect().map(|c| Box::new(c) as Box<dyn PdfConverter>);
        let libreoffice = LibreOffice::detect().map(|c| Box::new(c) as Box<dyn PdfConverter>);
        word.into_iter().chain(libreoffice).collect()
    }
}
