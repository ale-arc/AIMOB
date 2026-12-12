import { useCallback, useEffect, useLayoutEffect, useRef, useState } from 'react';
import type { RuntimeAppraisal } from '@aimob/contracts';
import {
  RECOVERY_DEBOUNCE_MS,
  recoveryDraft,
  type RecoveryContent,
  type RecoveryDraft,
  type RecoveryFailure,
  type RecoveryResult,
  type RecoveryStore,
} from './recovery';

export type RecoveryStatus =
  | { kind: 'idle' }
  | { kind: 'saved'; savedAt: string }
  | { kind: 'failed'; reason: RecoveryFailure };

export type Recovery = {
  status: RecoveryStatus;
  /** Rascunhos desta avaliação gravados antes (esta ou outra janela), ainda não resolvidos. */
  offers: RecoveryDraft[];
  /** Grava agora a edição em curso, sem esperar a pausa. */
  flush: () => RecoveryResult;
  /** Remove a recuperação desta janela: descarte explícito ou revisão confirmada. */
  discard: () => void;
  /** Toma um rascunho oferecido como edição desta janela e devolve seu conteúdo. */
  take: (draft: RecoveryDraft) => RecoveryContent;
  /** Descarta explicitamente um rascunho oferecido. */
  dismiss: (draft: RecoveryDraft) => void;
};

const systemNow = () => new Date();

/**
 * Recuperação automática da edição: grava após a pausa configurada enquanto houver trabalho
 * local, preserva a última edição ao fechar a janela e acompanha rascunhos de outras janelas
 * sem aplicá-los. Nunca chama o núcleo.
 */
export function useRecovery({
  store,
  appraisal,
  instanceId,
  content,
  active,
  debounceMs = RECOVERY_DEBOUNCE_MS,
  now = systemNow,
}: {
  store: RecoveryStore;
  appraisal: RuntimeAppraisal;
  instanceId: string;
  content: RecoveryContent;
  active: boolean;
  debounceMs?: number;
  now?: () => Date;
}): Recovery {
  const [status, setStatus] = useState<RecoveryStatus>({ kind: 'idle' });
  // A sessão de edição nunca se oferece a si mesma: sua chave só guarda a edição em curso.
  const [offers, setOffers] = useState<RecoveryDraft[]>(() =>
    store.list(appraisal.id, now()).filter(draft => draft.instanceId !== instanceId),
  );
  const latest = useRef({ content, active, appraisal });
  useLayoutEffect(() => {
    latest.current = { content, active, appraisal };
  });
  // Base de origem de um rascunho retomado: permanece declarada até a edição ser confirmada
  // ou descartada, para que uma reabertura volte a mostrar que a base mudou.
  const origin = useRef<{ revision: number; hash: string; forRevision: number } | null>(null);

  const write = useCallback(
    (written: RecoveryContent): RecoveryResult => {
      const base = latest.current.appraisal;
      const declared =
        origin.current && origin.current.forRevision === base.revision
          ? origin.current
          : { revision: base.revision, hash: base.documentHash };
      const result = store.save(
        recoveryDraft(
          {
            appraisalId: base.id,
            instanceId,
            baseRevision: declared.revision,
            baseHash: declared.hash,
          },
          written,
          now(),
        ),
      );
      setStatus(result.ok ? { kind: 'saved', savedAt: result.savedAt } : { kind: 'failed', reason: result.reason });
      return result;
    },
    [store, instanceId, now],
  );

  const flush = useCallback(() => write(latest.current.content), [write]);

  const signature = JSON.stringify(content);
  // Efeito de layout: cancelar a gravação adiada e liberar a chave acontecem no mesmo commit que
  // mostra a revisão confirmada. Num efeito passivo, a tela já dizia "confirmado" enquanto o
  // rascunho da edição confirmada continuava gravado, e um temporizador vencido podia regravá-lo.
  useLayoutEffect(() => {
    // Sem trabalho local (confirmado, registrado ou descartado), a chave desta sessão sai. Ela só
    // guarda a edição em curso; rascunhos preservados por outras sessões ficam intactos.
    if (!active) {
      store.remove(latest.current.appraisal.id, instanceId);
      origin.current = null;
      return;
    }
    const timer = setTimeout(() => {
      // Sem edição nova depois da confirmação, nada é regravado.
      if (latest.current.active) flush();
    }, debounceMs);
    return () => clearTimeout(timer);
  }, [active, signature, debounceMs, flush, store, instanceId]);

  useEffect(() => {
    // Gravação síncrona: é a proteção que vale no fechamento, sem prometer diálogo nem rede.
    const preserve = () => {
      if (latest.current.active) flush();
    };
    window.addEventListener('beforeunload', preserve);
    window.addEventListener('pagehide', preserve);
    return () => {
      window.removeEventListener('beforeunload', preserve);
      window.removeEventListener('pagehide', preserve);
    };
  }, [flush]);

  // Outra janela gravou ou removeu um rascunho desta avaliação: atualiza as ofertas, sem aplicar.
  useEffect(() => {
    const appraisalId = appraisal.id;
    const refresh = (event: StorageEvent) => {
      if (!store.isRecoveryKey(event.key, appraisalId)) return;
      setOffers(store.list(appraisalId, now()).filter(draft => draft.instanceId !== instanceId));
    };
    window.addEventListener('storage', refresh);
    return () => window.removeEventListener('storage', refresh);
  }, [store, appraisal.id, instanceId, now]);

  const discard = useCallback(() => {
    store.remove(latest.current.appraisal.id, instanceId);
    origin.current = null;
    setStatus({ kind: 'idle' });
  }, [store, instanceId]);

  const take = useCallback(
    (draft: RecoveryDraft) => {
      const taken: RecoveryContent = {
        document: draft.document,
        revisionReason: draft.revisionReason,
        restoring: draft.restoring,
        decisionReason: draft.decisionReason,
        panels: draft.panels,
      };
      // A base de origem continua declarada; a cópia desta sessão é gravada antes de liberar a de
      // origem, para que nenhuma fique sem cópia.
      origin.current = {
        revision: draft.baseRevision,
        hash: draft.baseHash,
        forRevision: latest.current.appraisal.revision,
      };
      const result = write(taken);
      if (result.ok && draft.instanceId !== instanceId) store.remove(draft.appraisalId, draft.instanceId);
      setOffers(previous => previous.filter(item => item !== draft));
      return taken;
    },
    [write, store, instanceId],
  );

  const dismiss = useCallback(
    (draft: RecoveryDraft) => {
      store.remove(draft.appraisalId, draft.instanceId);
      setOffers(previous => previous.filter(item => item !== draft));
    },
    [store],
  );

  return { status, offers, flush, discard, take, dismiss };
}
