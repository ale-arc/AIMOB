import { useQuery, useQueryClient } from '@tanstack/react-query';
import type { AimobClient, ReportPdf, ReportRecord } from '../../api';
import type { Act } from '../shared/step-props';

/** Como cada PDF se apresenta: os antigos dizem o programa que os converteu. */
function pdfLabel(pdf: ReportPdf): string {
  switch (pdf.renderer) {
    case 'aimob-engine':
      return `PDF do laudo, PDF/A-2b (layout ${pdf.rendererVersion})`;
    case 'word':
      return `PDF do laudo, convertido pelo Microsoft Word ${pdf.rendererVersion}`;
    case 'libreoffice':
      return `PDF do laudo, convertido pelo LibreOffice ${pdf.rendererVersion}`;
  }
}

/** PDF/A-2b do laudo, renderizado pelo AIMOB a partir da montagem selada (ADR 0050). */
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
  const pdfs = useQuery({
    queryKey: ['report-pdfs', report.id],
    queryFn: () => client.listReportPdfs(report.id),
  });

  return (
    <div className="runtime-report-pdfs">
      <div className="runtime-actions">
        <button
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
      {pdfs.data?.map(pdf => (
        <div key={pdf.id} className="runtime-actions">
          <span>{pdfLabel(pdf)}</span>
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
