import {
  integrityIncidents,
  verifiedRecords,
  type AimobClient,
  type ReportRecord,
  type SealedListItem,
} from '../../api';
import { reportModalityLabel } from '../../report-modality';
import { reportStatusLabel } from '../shared/labels';
import { IntegrityIncidentNote } from '../shared/IntegrityIncidentNote';
import type { Act } from '../shared/step-props';
import { ReportPdfs } from './ReportPdfs';

/** Versões geradas do laudo, com abertura, exportação do documento e PDF derivado. */
export function ReportVersions({
  client,
  reports,
  act,
}: {
  client: AimobClient;
  reports: SealedListItem<ReportRecord>[] | undefined;
  act: Act;
}) {
  return (
    <section className="runtime-card">
      <h2>Versões do laudo</h2>
      {verifiedRecords(reports ?? []).map(report => (
        <div key={report.id} className="runtime-report">
          <strong>Laudo {report.id.slice(0, 8)}</strong>
          <span>{reportStatusLabel[report.status] ?? report.status}</span>
          <span>{reportModalityLabel(report)}</span>
          {report.error && (
            <p role="alert" className="runtime-error">
              {report.error}
            </p>
          )}
          {report.artifact && (
            <div className="runtime-actions">
              <button
                onClick={() =>
                  act(async () => {
                    await client.openReportDocx(report.id);
                  })
                }
              >
                Abrir no sistema
              </button>
              <button
                onClick={() =>
                  act(async () => {
                    await client.exportReportDocx(report.id);
                  })
                }
              >
                Salvar como
              </button>
            </div>
          )}
          {report.artifact && <ReportPdfs client={client} report={report} act={act} />}
        </div>
      ))}
      {integrityIncidents(reports ?? []).map(incident => (
        <IntegrityIncidentNote
          key={incident.id}
          record="Laudo"
          identity={incident.id.slice(0, 8)}
          reason={incident.reason}
        />
      ))}
      {reports?.length === 0 && (
        <p>Nenhum laudo gerado para esta avaliação.</p>
      )}
    </section>
  );
}
