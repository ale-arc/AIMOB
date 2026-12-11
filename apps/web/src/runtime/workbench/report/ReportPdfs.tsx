import { useQuery, useQueryClient } from '@tanstack/react-query';
import type { AimobClient, ReportRecord } from '../../api';
import type { Act } from '../shared/step-props';
import { flavourLabel, reportPdfLabel } from './report-pdf-label';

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
