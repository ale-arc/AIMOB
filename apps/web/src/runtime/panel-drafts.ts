/**
 * Rascunhos dos painéis: textos em redação que vivem fora do documento (julgamento de
 * enquadramento, arbítrio, exclusão assistida, escolha de candidato).
 *
 * A `Workbench` mantém o registro e o soma ao trabalho local: ele entra na recuperação, no
 * indicador de alterações e na guarda de saída. Cada chave nomeia a referência imutável do ato
 * (execução, resultado, avaliando), de modo que um rascunho só volta ao mesmo contexto. Um
 * rascunho nunca pratica o ato: registrar continua sendo a ação explícita do painel.
 */
import { createContext, useCallback, useContext, useState, type SetStateAction } from 'react';
import type { Pending, PendingTarget } from './journey';

export type PanelDrafts = Readonly<Record<string, unknown>>;

export type PanelDraftRegistry = {
  drafts: PanelDrafts;
  /** Atualiza um rascunho; `undefined` o remove. */
  update: (key: string, next: (previous: unknown) => unknown) => void;
};

export const PanelDraftContext = createContext<PanelDraftRegistry | null>(null);

/** Registro mantido pelo dono do trabalho local. */
export function usePanelDraftRegistry() {
  const [drafts, setDrafts] = useState<PanelDrafts>({});
  const update = useCallback((key: string, next: (previous: unknown) => unknown) => {
    setDrafts(previous => {
      const value = next(previous[key]);
      if (value === undefined && !(key in previous)) return previous;
      const copy = { ...previous };
      if (value === undefined) delete copy[key];
      else copy[key] = value;
      return copy;
    });
  }, []);
  return { drafts, update, replace: setDrafts };
}

const resolve = <T,>(next: SetStateAction<T>, previous: T): T =>
  typeof next === 'function' ? (next as (value: T) => T)(previous) : next;

/**
 * Estado de rascunho de um painel. Dentro da bancada, vive no registro (recuperável e protegido
 * pela guarda); fora dela, por exemplo em testes isolados do painel, é estado local comum.
 * `clear` encerra o rascunho: depois do ato registrado ou de um descarte explícito.
 */
export function usePanelDraft<T>(
  key: string,
  initial: () => T,
): [T, (next: SetStateAction<T>) => void, () => void] {
  const registry = useContext(PanelDraftContext);
  const [baseline] = useState(initial);
  const [local, setLocal] = useState<T>(baseline);
  const stored = registry?.drafts[key] as T | undefined;
  const value = registry ? (stored ?? baseline) : local;
  const update = registry?.update;
  const set = useCallback(
    (next: SetStateAction<T>) => {
      if (update) update(key, previous => resolve(next, (previous as T | undefined) ?? baseline));
      else setLocal(previous => resolve(next, previous));
    },
    [update, key, baseline],
  );
  const clear = useCallback(() => {
    if (update) update(key, () => undefined);
    else setLocal(baseline);
  }, [update, key, baseline]);
  return [value, set, clear];
}

/**
 * Pendência de edição de cada rascunho de painel, com destino no painel de origem. As chaves
 * trazem a referência imutável: `framing:execução/resultado/avaliando`, `candidate:execução`,
 * `exclusion:modo:elementos`; o arbítrio guarda `execução/avaliando` no próprio valor.
 */
export function panelDraftPending(drafts: PanelDrafts): Pending[] {
  return Object.entries(drafts).map(([key, value]) => {
    const [kind, ...rest] = key.split(':');
    const reference = rest.join(':');
    switch (kind) {
      case 'framing': {
        const [executionId, , subjectId] = reference.split('/');
        return pending(key, 'julgamento de enquadramento em redação, ainda não registrado.', {
          step: 'Laudo',
          ...(executionId ? { executionId } : {}),
          ...(subjectId ? { subjectId } : {}),
        });
      }
      case 'adoption': {
        const [executionId, subjectId] = String((value as { key?: unknown }).key ?? '').split('/');
        return pending(key, 'valor adotado e justificativa de arbítrio em redação, ainda não registrados.', {
          step: 'Laudo',
          ...(executionId ? { executionId } : {}),
          ...(subjectId ? { subjectId } : {}),
        });
      }
      case 'exclusion':
        return pending(key, 'justificativas de exclusão ou restauração assistida em redação.', {
          step: 'Amostra',
        });
      case 'candidate':
        return pending(key, 'justificativa de escolha de candidato em redação.', {
          step: 'Resultado',
          ...(reference ? { executionId: reference } : {}),
        });
      default:
        return pending(key, 'rascunho de painel em redação.', { step: 'Caso' });
    }
  });
}

const pending = (key: string, message: string, target: PendingTarget): Pending => ({
  id: `panel:${key}`,
  kind: 'editing',
  message: message.charAt(0).toUpperCase() + message.slice(1),
  target,
});
