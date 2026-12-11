import {
  stepStateLabel,
  type Journey,
  type JourneyStep,
  type PendingTarget,
} from './journey';

/**
 * Painel de etapas: cada etapa continua aberta à inspeção, com seu estado ao lado. As
 * pendências levam ao campo, avaliando ou execução de origem; nenhuma pratica ato algum.
 */
export function JourneyPanel({
  journey,
  current,
  subjectLabel,
  onOpen,
}: {
  journey: Journey;
  current: JourneyStep;
  /** Avaliando em foco, exibido nas etapas por avaliando quando houver mais de um. */
  subjectLabel?: string | undefined;
  onOpen: (target: PendingTarget) => void;
}) {
  return (
    <>
      <nav className="runtime-tabs runtime-journey" aria-label="Etapas da avaliação">
        {journey.steps.map(({ step, state }) => {
          const perSubject = subjectLabel && (step === 'Resultado' || step === 'Laudo');
          return (
            <div key={step} className="runtime-step" data-state={state}>
              <button
                aria-current={current === step ? 'step' : undefined}
                onClick={() => onOpen({ step })}
              >
                {step}
              </button>
              <small className={`runtime-step-state ${state}`}>
                {stepStateLabel[state]}
                {perSubject ? ` · ${subjectLabel}` : ''}
              </small>
            </div>
          );
        })}
      </nav>
      <p className="runtime-journey-legend">
        Método ativo: {journey.method === 'factors' ? 'tratamento por fatores' : 'regressão'}.
        “Dados confirmados” indica dados registrados numa revisão; não declara conformidade
        normativa.
      </p>
      {journey.pending.length > 0 && (
        <details className="runtime-pending" open>
          <summary>Pendências ({journey.pending.length})</summary>
          <ul aria-label="Pendências da avaliação">
            {journey.pending.map(item => (
              <li key={item.id} data-kind={item.kind}>
                <button type="button" className="runtime-link" onClick={() => onOpen(item.target)}>
                  {item.target.step}: {item.message}
                </button>
              </li>
            ))}
          </ul>
        </details>
      )}
    </>
  );
}
