import { useQuery, useQueryClient } from '@tanstack/react-query';
import type { AimobClient, PdfaFlavour, ReportPdf, ReportRecord } from '../../api';
import type { Act } from '../shared/step-props';

const converterLabel = { word: 'Microsoft Word', libreoffice: 'LibreOffice' } as const;
const flavourLabel = { '1b': 'PDF/A-1b', '2b': 'PDF/A-2b' } as const satisfies Record<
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

/**
 * PDF derivado do DOCX de um laudo, pelo conversor já instalado no computador, e o PDF/A ao lado,
 * validado pelo veraPDF quando instalado. Sem conversor, a interface explica o motivo e o laudo
 * continua em DOCX.
 */
export function ReportPdfs({
  client,
  report,
  act,
}: {
  client: AimobClient;
  report: ReportRecord;
  act: Act;
}) {
  const queryClient = useQueryClient();
  const converters = useQuery({
    queryKey: ['report-pdf-converters'],
    queryFn: () => client.reportPdfConverters(),
    staleTime: Infinity,
  });
  const pdfs = useQuery({
    queryKey: ['report-pdfs', report.id],
    queryFn: () => client.listReportPdfs(report.id),
  });
  const available = (converters.data?.converters.length ?? 0) > 0;
  const pdfa = converters.data?.pdfa;
  const refresh = () => queryClient.invalidateQueries({ queryKey: ['report-pdfs', report.id] });

  return (
    <div className="runtime-report-pdfs">
      <div className="runtime-actions">
        <button
          disabled={!available}
          onClick={() =>
            act(async () => {
              await client.generateReportPdf(report.id);
              await refresh();
            })
          }
        >
          Gerar PDF
        </button>
        <button
          disabled={!pdfa?.flavour}
          onClick={() =>
            act(async () => {
              await client.generateReportPdfa(report.id);
              await refresh();
            })
          }
        >
          {pdfa?.flavour ? `Gerar ${flavourLabel[pdfa.flavour]}` : 'Gerar PDF/A'}
        </button>
      </div>
      {converters.data?.unavailableReason && <p>{converters.data.unavailableReason}</p>}
      {pdfa?.notice && pdfa.notice !== converters.data?.unavailableReason && (
        <p>{pdfa.notice}</p>
      )}
      {pdfa?.flavour && pdfa.validatorNotice && <p>{pdfa.validatorNotice}</p>}
      {pdfs.data?.map(pdf => (
        <div key={pdf.id} className="runtime-actions">
          <span>{reportPdfLabel(pdf)}</span>
          <button
            onClick={() =>
              act(async () => {
                await client.openReportPdf(pdf.id);
              })
            }
          >
            Abrir PDF
          </button>
          {pdf.pdfa?.report && (
            <button
              onClick={() =>
                act(async () => {
                  await client.openReportPdfaReport(pdf.id);
                })
              }
            >
              Abrir relatório de validação
            </button>
          )}
        </div>
      ))}
    </div>
  );
}
