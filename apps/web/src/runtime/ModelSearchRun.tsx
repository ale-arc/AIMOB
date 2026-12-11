import { useState } from 'react';
import { AimobClientError, type AimobClient, type SearchProgress } from './api';

const count = (value: number) => value.toLocaleString('pt-BR');

/**
 * Início da busca de modelos com progresso e cancelamento. A busca cancelada não grava nada: a
 * avaliação continua na mesma revisão e a lista de execuções não muda.
 */
export function ModelSearchRun({
  client,
  appraisalId,
  revision,
  disabled,
  act,
  onExecuted,
}: {
  client: AimobClient;
  appraisalId: string;
  revision: number;
  disabled: boolean;
  /** Operação comum da bancada: marca pendência e mostra a falha no alerta. */
  act: (action: () => Promise<void>) => Promise<void>;
  onExecuted: (executionId: string) => Promise<void>;
}) {
  const [progress, setProgress] = useState<SearchProgress | null>(null);
  const [cancelling, setCancelling] = useState(false);
  const [notice, setNotice] = useState('');

  async function search() {
    setNotice('');
    setProgress({ evaluated: 0, planned: 0 });
    await act(async () => {
      try {
        const execution = await client.runModelSearch(appraisalId, revision, setProgress);
        await onExecuted(execution.id);
      } catch (cause) {
        if (cause instanceof AimobClientError && cause.code === 'cancelled') {
          setNotice('Busca cancelada. Nada foi gravado e a avaliação continua como estava.');
          return;
        }
        throw cause;
      } finally {
        setProgress(null);
        setCancelling(false);
      }
    });
  }

  async function cancel() {
    setCancelling(true);
    try {
      await client.cancelExecution(appraisalId);
    } catch {
      setCancelling(false);
    }
  }

  return (
    <>
      <button disabled={disabled || progress !== null} onClick={() => void search()}>
        Buscar modelos
      </button>
      {progress && (
        <div className="runtime-search-progress" role="status" aria-label="Progresso da busca">
          <progress
            aria-label="Candidatos avaliados"
            value={progress.evaluated}
            max={Math.max(progress.planned, 1)}
          />
          <span>
            {progress.planned > 0
              ? `${count(progress.evaluated)} de ${count(progress.planned)} candidatos avaliados`
              : 'Preparando a busca…'}
          </span>
          <button disabled={cancelling} onClick={() => void cancel()}>
            {cancelling ? 'Cancelando…' : 'Cancelar busca'}
          </button>
        </div>
      )}
      {notice && <p className="runtime-notice">{notice}</p>}
    </>
  );
}
