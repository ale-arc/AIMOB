import { useId, useState } from 'react';
import { recoveryFailureMessage, type RecoveryResult } from './recovery';

/** Trabalho local da avaliação aberta, exposto ao coordenador de transição. */
export type PendingChanges = {
  /** Há alterações do documento que podem virar uma revisão. */
  canConfirm: boolean;
  /** Confirma a revisão com a justificativa em edição; falso quando o núcleo recusa. */
  confirm: () => Promise<boolean>;
  /** Grava a recuperação local agora. */
  preserve: () => RecoveryResult;
  /** Descarta explicitamente a recuperação desta janela. */
  discard: () => void;
};

/**
 * Proteção antes de sair da avaliação com trabalho local. Cada ação é concreta; uma
 * confirmação recusada ou uma recuperação que falhou mantém a pessoa na avaliação.
 */
export function TransitionDialog({
  destination,
  changes,
  onProceed,
  onCancel,
}: {
  destination: string;
  changes: PendingChanges;
  onProceed: () => void;
  onCancel: () => void;
}) {
  const titleId = useId();
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState('');

  async function confirm() {
    setBusy(true);
    setFailure('');
    const saved = await changes.confirm();
    setBusy(false);
    if (saved) onProceed();
    else
      setFailure(
        'A revisão não foi confirmada. As alterações e a recuperação local continuam disponíveis; nada foi salvo.',
      );
  }

  function preserve() {
    const result = changes.preserve();
    if (result.ok) onProceed();
    else setFailure(recoveryFailureMessage[result.reason]);
  }

  return (
    <div className="runtime-modal-backdrop">
      <section
        className="runtime-card runtime-modal"
        role="dialog"
        aria-modal="true"
        aria-labelledby={titleId}
      >
        <h2 id={titleId}>Alterações locais pendentes</h2>
        <p>
          Antes de {destination}, escolha o destino das alterações desta avaliação que ainda não
          foram confirmadas.
        </p>
        {failure && (
          <p role="alert" className="runtime-error">
            {failure}
          </p>
        )}
        <div className="runtime-actions">
          <button type="button" autoFocus disabled={busy} onClick={onCancel}>
            Cancelar
          </button>
          {changes.canConfirm && (
            <button type="button" className="primary" disabled={busy} onClick={() => void confirm()}>
              Confirmar revisão e continuar
            </button>
          )}
          <button type="button" disabled={busy} onClick={preserve}>
            Preservar recuperação e continuar
          </button>
          <button
            type="button"
            className="danger"
            disabled={busy}
            onClick={() => {
              changes.discard();
              onProceed();
            }}
          >
            Descartar alterações e continuar
          </button>
        </div>
      </section>
    </div>
  );
}
