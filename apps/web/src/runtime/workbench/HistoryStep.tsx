import { useQuery } from '@tanstack/react-query';
import type { StepProps } from './shared/step-props';
import { PublishedFields } from '../PublishedFields';
import { IntegrityIncidentNote } from './shared/IntegrityIncidentNote';

/** Etapa Histórico: revisões confirmadas e preparo de restauração como nova revisão. */
export function HistoryStep({
  client,
  appraisal,
  canEdit,
  setDocument,
  openStep,
}: Pick<StepProps, 'client' | 'appraisal' | 'canEdit' | 'setDocument' | 'openStep'>) {
  const history = useQuery({
    queryKey: ['history', appraisal.id, appraisal.revision],
    queryFn: () => client.listAppraisalHistory(appraisal.id),
  });

  return (
    <section className="runtime-card">
      <h2>Revisões confirmadas</h2>
      {history.data?.map(revision =>
        revision.kind === 'integrityIncident' ? (
          <IntegrityIncidentNote
            key={String(revision.revision)}
            record="Revisão"
            identity={String(revision.revision)}
            reason={revision.reason}
          />
        ) : (
          <details key={String(revision.revision)}>
            <summary>
              Revisão {String(revision.revision)} · {revision.justification}
            </summary>
            <PublishedFields
              caption={`Documento da revisão ${String(revision.revision)}`}
              value={revision.document}
            />
            <button
              disabled={!canEdit}
              onClick={() => {
                setDocument(structuredClone(revision.document));
                openStep('Caso');
              }}
            >
              Preparar restauração como nova revisão
            </button>
          </details>
        ),
      )}
    </section>
  );
}
