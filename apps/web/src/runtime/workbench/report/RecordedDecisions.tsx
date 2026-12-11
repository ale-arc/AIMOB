import { object, type AimobClient, type DecisionRecord } from '../../api';
import { DecisionSummary } from '../../AdoptionPanel';

/** Decisões persistidas: escolha da que gera o laudo e tabela da base para adoção. */
export function RecordedDecisions({
  client,
  appraisalId,
  decisions,
  error,
  decisionId,
  onSelect,
}: {
  client: AimobClient;
  appraisalId: string;
  decisions: DecisionRecord[] | undefined;
  error: Error | null;
  decisionId: string;
  onSelect: (decisionId: string) => void;
}) {
  return (
    <>
      <label>
        Decisões registradas
        <select
          aria-label="Decisão registrada"
          value={decisionId}
          onChange={e => onSelect(e.target.value)}
        >
          <option value="">Selecione uma decisão persistida</option>
          {decisions?.map(decision => (
            <option key={decision.id} value={decision.id}>
              {String(object(decision.document.subject).designation)} ·{' '}
              {String(decision.document.value)} {String(decision.document.unit)} ·{' '}
              {decision.id.slice(0, 8)}
            </option>
          ))}
        </select>
      </label>
      {error && (
        <p role="alert" className="runtime-error">
          {error.message}
        </p>
      )}
      {decisions && decisions.length > 0 && (
        <div className="runtime-table-wrap">
          <table aria-label="Decisões e base para adoção">
            <thead>
              <tr>
                <th scope="col">Avaliando</th>
                <th scope="col">Valor adotado</th>
                <th scope="col">Estimativa</th>
                <th scope="col">Campo de arbítrio</th>
                <th scope="col">Justificativa</th>
              </tr>
            </thead>
            <tbody>
              {decisions.map(decision => (
                <DecisionSummary
                  key={decision.id}
                  client={client}
                  appraisalId={appraisalId}
                  decision={decision}
                />
              ))}
            </tbody>
          </table>
        </div>
      )}
      {decisionId && <p>Decisão registrada: {decisionId.slice(0, 12)}</p>}
    </>
  );
}
