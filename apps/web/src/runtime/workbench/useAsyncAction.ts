import { useState } from 'react';

/** Operação em curso da bancada e a última falha exibida no alerta comum. */
export function useAsyncAction() {
  const [error, setError] = useState('');
  const [pending, setPending] = useState(false);

  async function act(action: () => Promise<void>) {
    setPending(true);
    setError('');
    try {
      await action();
    } catch (e) {
      setError(e instanceof Error ? e.message : 'A operação falhou.');
    } finally {
      setPending(false);
    }
  }

  /** Marca a bancada como ocupada sem capturar a falha: quem chamou a trata. */
  async function whilePending(action: () => Promise<void>) {
    setPending(true);
    try {
      await action();
    } finally {
      setPending(false);
    }
  }

  return { error, pending, act, whilePending };
}
