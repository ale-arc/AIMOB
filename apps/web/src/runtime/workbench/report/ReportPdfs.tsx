import { useQuery, useQueryClient } from '@tanstack/react-query';
import type { AimobClient, ReportRecord } from '../../api';
import type { Act } from '../shared/step-props';

const converterLabel = { word: 'Microsoft Word', libreoffice: 'LibreOffice' } as const;

/**
 * PDF derivado do DOCX de um laudo, pelo conversor já instalado no computador. Sem conversor, a
 * interface explica o motivo e o laudo continua em DOCX.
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

  return (
    <div className="runtime-report-pdfs">
      <div className="runtime-actions">
        <button
          disabled={!available}
          onClick={() =>
            act(async () => {
              await client.generateReportPdf(report.id);
              await queryClient.invalidateQueries({ queryKey: ['report-pdfs', report.id] });
            })
          }
        >
          Gerar PDF
        </button>
      </div>
      {converters.data?.unavailableReason && <p>{converters.data.unavailableReason}</p>}
      {pdfs.data?.map(pdf => (
        <div key={pdf.id} className="runtime-actions">
          <span>
            PDF derivado ({converterLabel[pdf.converter]} {pdf.converterVersion})
          </span>
          <button
            onClick={() =>
              act(async () => {
                await client.openReportPdf(pdf.id);
              })
            }
          >
            Abrir PDF
          </button>
        </div>
      ))}
    </div>
  );
}
