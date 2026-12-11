import { useId, useState } from 'react';
import { usePanelDraft } from './panel-drafts';
import { justificationProblem, type ElementDecision } from './sanitation';

/**
 * Diálogo da exclusão assistida e da restauração. Cada elemento tem justificativa própria,
 * pré-preenchida e editável, e confirmação individual: nada é excluído sem ela.
 */
export function ExclusionDialog({
  mode,
  decisions,
  busy,
  error = '',
  onConfirm,
  onCancel,
}: {
  mode: 'exclude' | 'restore';
  decisions: readonly ElementDecision[];
  busy: boolean;
  error?: string;
  onConfirm: (decisions: ElementDecision[]) => void;
  onCancel: () => void;
}) {
  const titleId = useId();
  // As justificativas em redação são recuperáveis; a confirmação individual, ato do
  // profissional, nunca é: ela recomeça vazia a cada abertura.
  const [drafts, setDrafts, clearDrafts] = usePanelDraft(
    `exclusion:${mode}:${decisions.map(decision => decision.elementId).join(',')}`,
    () => decisions.map(decision => ({ ...decision })),
  );
  const [confirmed, setConfirmed] = useState<ReadonlySet<string>>(new Set());
  const [attempted, setAttempted] = useState(false);
  const verb = mode === 'exclude' ? 'Excluir' : 'Restaurar';
  const problems = drafts.map(draft => justificationProblem(draft.justification));
  const allConfirmed = drafts.every(draft => confirmed.has(draft.elementId));

  function submit() {
    setAttempted(true);
    if (!allConfirmed || problems.some(Boolean)) return;
    onConfirm(drafts);
    clearDrafts();
  }

  return (
    <div className="runtime-modal-backdrop">
      <section
        className="runtime-card runtime-modal"
        role="dialog"
        aria-modal="true"
        aria-labelledby={titleId}
      >
        <h2 id={titleId}>
          {mode === 'exclude' ? 'Exclusão assistida' : 'Restauração'} de {drafts.length}{' '}
          {drafts.length === 1 ? 'elemento' : 'elementos'}
        </h2>
        <p>
          {mode === 'exclude'
            ? 'Cada elemento gera uma decisão própria na amostra auditada. Revise a justificativa e confirme um a um.'
            : 'Cada restauração gera uma decisão própria na amostra auditada, com justificativa.'}
        </p>
        {drafts.map((draft, index) => {
          const problem = problems[index];
          return (
            <fieldset key={draft.elementId} className="runtime-exclusion-item">
              <legend>Elemento {draft.elementId}</legend>
              <label>
                Justificativa de {draft.elementId}
                <textarea
                  rows={3}
                  value={draft.justification}
                  disabled={busy}
                  onChange={e => {
                    const next = [...drafts];
                    next[index] = { ...draft, justification: e.target.value };
                    setDrafts(next);
                  }}
                />
              </label>
              {(attempted || draft.justification !== decisions[index]?.justification) &&
                problem && (
                  <p role="alert" className="runtime-error">
                    {draft.elementId}: {problem}
                  </p>
                )}
              <label className="runtime-check">
                <input
                  type="checkbox"
                  disabled={busy}
                  checked={confirmed.has(draft.elementId)}
                  onChange={e => {
                    const next = new Set(confirmed);
                    if (e.target.checked) next.add(draft.elementId);
                    else next.delete(draft.elementId);
                    setConfirmed(next);
                  }}
                />
                Confirmo {mode === 'exclude' ? 'a exclusão' : 'a restauração'} de{' '}
                {draft.elementId}
              </label>
            </fieldset>
          );
        })}
        {attempted && !allConfirmed && (
          <p role="alert" className="runtime-error">
            Confirme individualmente cada elemento antes de prosseguir.
          </p>
        )}
        {error && (
          <p role="alert" className="runtime-error">
            {error}
          </p>
        )}
        <div className="runtime-actions">
          <button
            type="button"
            autoFocus
            disabled={busy}
            onClick={() => {
              clearDrafts();
              onCancel();
            }}
          >
            Cancelar
          </button>
          <button type="button" className="danger" disabled={busy} onClick={submit}>
            {verb} {drafts.length} {drafts.length === 1 ? 'elemento' : 'elementos'}
          </button>
        </div>
      </section>
    </div>
  );
}
