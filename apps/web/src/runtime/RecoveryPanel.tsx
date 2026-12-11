import { useState } from 'react';
import type { RuntimeAppraisal } from '@aimob/contracts';
import { changedSteps } from './journey';
import { recoveryFailureMessage, type RecoveryDraft } from './recovery';
import type { RecoveryStatus } from './useRecovery';

const time = (iso: string) => new Date(iso).toLocaleString('pt-BR');

/** Alcance real da proteção local: quando gravou ou por que não pôde gravar. */
export function RecoveryStatusLine({ status, active }: { status: RecoveryStatus; active: boolean }) {
  if (status.kind === 'failed') {
    return (
      <p role="alert" className="runtime-error">
        {recoveryFailureMessage[status.reason]}
      </p>
    );
  }
  if (!active) return null;
  return (
    <p aria-live="polite" className="runtime-recovery-status">
      {status.kind === 'saved'
        ? `Recuperação local gravada em ${time(status.savedAt)}. Ela não é uma revisão confirmada.`
        : 'Alterações em edição; a recuperação local é gravada após uma pausa.'}
    </p>
  );
}

/**
 * Rascunhos recuperáveis da avaliação. Cada um declara sua base; a pessoa compara com a revisão
 * atual e escolhe retomar ou descartar. Nada é aplicado por conta própria.
 */
export function RecoveryOffers({
  appraisal,
  offers,
  blocked,
  busy,
  onTake,
  onDismiss,
}: {
  appraisal: RuntimeAppraisal;
  offers: readonly RecoveryDraft[];
  /** Há edição local nesta sessão: retomar outro rascunho a substituiria. */
  blocked: boolean;
  busy: boolean;
  onTake: (draft: RecoveryDraft) => void;
  onDismiss: (draft: RecoveryDraft) => void;
}) {
  if (offers.length === 0) return null;
  return (
    <section className="runtime-card runtime-recovery" aria-label="Rascunhos recuperáveis">
      <h2>Rascunho de recuperação disponível</h2>
      <p>
        Um rascunho local não é revisão confirmada. Compare a base antes de retomar; a retomada
        só prepara a edição, e a confirmação continua explícita.
      </p>
      {blocked && (
        <p className="runtime-notice">
          Confirme ou descarte as alterações em edição antes de retomar um rascunho.
        </p>
      )}
      {offers.map(draft => (
        <RecoveryOffer
          key={`${draft.instanceId}:${draft.savedAt}`}
          appraisal={appraisal}
          draft={draft}
          disabled={blocked || busy}
          busy={busy}
          onTake={onTake}
          onDismiss={onDismiss}
        />
      ))}
    </section>
  );
}

function RecoveryOffer({
  appraisal,
  draft,
  disabled,
  busy,
  onTake,
  onDismiss,
}: {
  appraisal: RuntimeAppraisal;
  draft: RecoveryDraft;
  disabled: boolean;
  busy: boolean;
  onTake: (draft: RecoveryDraft) => void;
  onDismiss: (draft: RecoveryDraft) => void;
}) {
  // Base diferente exige uma segunda conferência explícita antes de retomar.
  const [checked, setChecked] = useState(false);
  const current = draft.baseRevision === appraisal.revision && draft.baseHash === appraisal.documentHash;
  const sections = changedSteps(appraisal.document, draft.document);
  return (
    <article className="runtime-recovery-offer">
      <p>
        Gravado em {time(draft.savedAt)}, sobre a revisão {draft.baseRevision} (hash{' '}
        {draft.baseHash.slice(0, 12)}).
      </p>
      <p>
        {current
          ? 'A base de origem continua atual.'
          : `A base mudou: a revisão atual é ${appraisal.revision} (hash ${appraisal.documentHash.slice(0, 12)}).`}{' '}
        {sections.length > 0
          ? `Seções que o rascunho substitui na edição: ${sections.join(', ')}.`
          : 'Sem diferenças de dados em relação à revisão atual.'}
      </p>
      {!current && (
        <label className="runtime-check">
          <input type="checkbox" checked={checked} onChange={e => setChecked(e.target.checked)} />
          Conferi que retomar substitui, na edição, essas seções da revisão {appraisal.revision}.
        </label>
      )}
      <div className="runtime-actions">
        <button
          type="button"
          className="primary"
          disabled={disabled || (!current && !checked)}
          onClick={() => onTake(draft)}
        >
          {current ? 'Retomar rascunho' : 'Retomar sobre a revisão atual'}
        </button>
        <button type="button" disabled={busy} onClick={() => onDismiss(draft)}>
          Descartar rascunho
        </button>
      </div>
    </article>
  );
}
