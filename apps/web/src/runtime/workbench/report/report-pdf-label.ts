import type { PdfaFlavour, ReportPdf } from '../../api';

export const converterLabel = { word: 'Microsoft Word', libreoffice: 'LibreOffice' } as const;

export const flavourLabel = { '1b': 'PDF/A-1b', '2b': 'PDF/A-2b' } as const satisfies Record<
  PdfaFlavour,
  string
>;

/**
 * Rótulo de um PDF do laudo. Só o resultado `conforme` diz que o PDF é PDF/A: o reprovado nunca
 * recebe rótulo de conformidade, e o não validado diz que a declaração é do conversor.
 */
export function reportPdfLabel(pdf: ReportPdf): string {
  const converter = `${converterLabel[pdf.converter]} ${pdf.converterVersion}`;
  const evidence = pdf.pdfa;
  if (!evidence) {
    return `PDF derivado (${converter})`;
  }
  const flavour = flavourLabel[evidence.flavour];
  const validator = evidence.validator
    ? `${evidence.validator.label} ${evidence.validator.version}`
    : '';
  switch (evidence.result) {
    case 'conforme':
      return `${flavour} validado pelo ${validator} (${converter})`;
    case 'reprovado':
      return `PDF reprovado na validação PDF/A pelo ${validator}; não é ${flavour} (${converter})`;
    case 'nao_validado':
      return `${flavour} declarado pelo conversor, não validado (${converter})`;
  }
}
