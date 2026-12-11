import { useQuery } from '@tanstack/react-query';
import type { StepProps } from './shared/step-props';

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
      {history.data?.map(revision => (
        <details key={String(revision.revision)}>
          <summary>
            Revisão {String(revision.revision)} · {revision.justification}
          </summary>
          <pre className="runtime-json">{JSON.stringify(revision.document, null, 2)}</pre>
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
      ))}
    </section>
  );
}
