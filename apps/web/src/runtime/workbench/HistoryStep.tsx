import { useState } from 'react';
import { useQuery } from '@tanstack/react-query';
import type { RuntimeDocument } from '@aimob/contracts';
import type { VerifiedAppraisalRevision } from '../../client';
import type { StepProps } from './shared/step-props';
import { PublishedFields } from '../PublishedFields';
import { IntegrityIncidentNote } from './shared/IntegrityIncidentNote';

/**
 * A confirmed revision. Its document has one row per field, thousands for a large sample, so the
 * table is mounted only while the `details` is open.
 */
function RevisionEntry({
  revision,
  canEdit,
  onRestore,
}: {
  revision: VerifiedAppraisalRevision;
  canEdit: boolean;
  onRestore: () => void;
}) {
  const [open, setOpen] = useState(false);
  return (
    <details onToggle={event => setOpen(event.currentTarget.open)}>
      <summary>
        Revisão {String(revision.revision)} · {revision.justification}
      </summary>
      {open && (
        <PublishedFields
          caption={`Documento da revisão ${String(revision.revision)}`}
          value={revision.document}
        />
      )}
      <button disabled={!canEdit} onClick={onRestore}>
        Preparar restauração como nova revisão
      </button>
    </details>
  );
}

/** Etapa Histórico: revisões confirmadas e preparo de restauração como nova revisão. */
export function HistoryStep({
  client,
  appraisal,
  canEdit,
  openStep,
  onRestore,
}: Pick<StepProps, 'client' | 'appraisal' | 'canEdit' | 'openStep'> & {
  onRestore: (document: RuntimeDocument) => void;
}) {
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
          <RevisionEntry
            key={String(revision.revision)}
            revision={revision}
            canEdit={canEdit}
            onRestore={() => {
              onRestore(revision.document);
              openStep('Caso');
            }}
          />
        ),
      )}
    </section>
  );
}
