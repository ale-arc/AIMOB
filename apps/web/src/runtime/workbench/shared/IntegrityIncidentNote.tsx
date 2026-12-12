import type { IntegrityIncident } from '../../api';

const of = {
  Revisão: 'da revisão',
  Execução: 'da execução',
  Enquadramento: 'do enquadramento',
  Decisão: 'da decisão',
  Fonte: 'da fonte',
  Laudo: 'do laudo',
  Memória: 'da memória',
} as const;

/**
 * Registro que diverge do selo numa lista. Só a identidade e o motivo chegam do núcleo: o
 * incidente é mostrado, sem ação e sem conteúdo.
 */
export function IntegrityIncidentNote({
  record,
  identity,
  reason,
}: {
  record: keyof typeof of;
  identity: string;
  reason: string;
}) {
  return (
    <div
      className="runtime-case-incident runtime-incident-note"
      role="note"
      aria-label={`Incidente de integridade ${of[record]} ${identity}`}
    >
      <strong>
        {record} {identity} · Incidente de integridade
      </strong>
      <small>{reason}</small>
    </div>
  );
}

/** Os incidentes de uma lista cujo registro se identifica só pelo `id`. */
export function IntegrityIncidentNotes({
  record,
  incidents,
}: {
  record: keyof typeof of;
  incidents: readonly IntegrityIncident[];
}) {
  return incidents.map(incident => (
    <IntegrityIncidentNote
      key={incident.id}
      record={record}
      identity={incident.id.slice(0, 8)}
      reason={incident.reason}
    />
  ));
}
