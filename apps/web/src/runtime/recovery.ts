/**
 * Recuperação local da edição: contrato versionado e armazenamento no dispositivo.
 *
 * O rascunho de recuperação protege dados em edição; não é revisão, execução nem ato
 * profissional. Ele declara a base de onde partiu (revisão e hash do documento) para que a
 * pessoa compare com a base atual antes de retomar. Nada aqui grava no núcleo.
 *
 * Modo offline (ADR 0042): não há usuário autenticado nem organização. A identidade do
 * rascunho é avaliação + sessão de edição; o prefixo versionado da chave isola o contrato.
 */
import type { RuntimeDocument } from '@aimob/contracts';
import { unwrittenReason, type ReasonDraft } from './workbench/revision-reason';

export const RECOVERY_CONTRACT_VERSION = 2;
/** Contrato da v0.1.0: lido até os rascunhos dela vencerem, nunca gravado. */
const PUBLISHED_V1 = 1;
/** Pausa sem novas edições antes de gravar a recuperação. */
export const RECOVERY_DEBOUNCE_MS = 1000;
/** Prazo de guarda local desde a última alteração; não se aplica a registros confirmados. */
export const RECOVERY_RETENTION_MS = 7 * 24 * 60 * 60 * 1000;

const prefixOf = (version: number, appraisalId: string) => `aimob.recovery.v${version}:${appraisalId}:`;
const prefixesOf = (appraisalId: string) =>
  [RECOVERY_CONTRACT_VERSION, PUBLISHED_V1].map(version => prefixOf(version, appraisalId));

/** Conteúdo em edição: somente dados do documento, motivo da revisão e justificativas. */
export type RecoveryContent = {
  document: RuntimeDocument;
  /** Motivo em redação; a sugestão não é gravada, porque se refaz sobre a base da retomada. */
  revisionReason: ReasonDraft;
  decisionReason: string;
  /** Rascunhos dos painéis, por chave da referência imutável do ato (ver panel-drafts.ts). */
  panels: Readonly<Record<string, unknown>>;
};

export type RecoveryDraft = RecoveryContent & {
  contractVersion: typeof RECOVERY_CONTRACT_VERSION;
  appraisalId: string;
  instanceId: string;
  baseRevision: number;
  baseHash: string;
  savedAt: string;
};

export type RecoveryFailure = 'unavailable' | 'quota';
export type RecoveryResult = { ok: true; savedAt: string } | { ok: false; reason: RecoveryFailure };

export const recoveryFailureMessage: Record<RecoveryFailure, string> = {
  unavailable:
    'A recuperação local não está disponível neste dispositivo. As alterações continuam em memória: confirme a revisão ou exporte um backup.',
  quota:
    'Não há espaço local para gravar a recuperação. As alterações continuam em memória: confirme a revisão ou exporte um backup.',
};

/** Porta de armazenamento: o adaptador do navegador e o de teste cumprem o mesmo contrato. */
export type RecoveryStore = {
  save(draft: RecoveryDraft): RecoveryResult;
  /** Rascunhos válidos da avaliação, já sem os expirados. */
  list(appraisalId: string, now?: Date): RecoveryDraft[];
  remove(appraisalId: string, instanceId: string): void;
  removeAppraisal(appraisalId: string): void;
  /** Avaliação de um evento de outra janela, quando ele trata de rascunho desta avaliação. */
  isRecoveryKey(key: string | null, appraisalId: string): boolean;
};

const keyOf = (appraisalId: string, instanceId: string) =>
  `${prefixOf(RECOVERY_CONTRACT_VERSION, appraisalId)}${instanceId}`;

/** Monta o rascunho copiando só os campos do contrato; nada de sessão, credencial ou URL. */
export function recoveryDraft(
  base: { appraisalId: string; instanceId: string; baseRevision: number; baseHash: string },
  content: RecoveryContent,
  now: Date,
): RecoveryDraft {
  return {
    contractVersion: RECOVERY_CONTRACT_VERSION,
    appraisalId: base.appraisalId,
    instanceId: base.instanceId,
    baseRevision: base.baseRevision,
    baseHash: base.baseHash,
    savedAt: now.toISOString(),
    document: content.document,
    revisionReason: content.revisionReason,
    decisionReason: content.decisionReason,
    panels: content.panels,
  };
}

/** Texto que a v0.1.0 gravava quando o avaliador não escrevia motivo. */
const V1_DEFAULT_REASON = 'Atualização dos dados da avaliação.';

/** Motivo do contrato 1, que era um texto só: o padrão e o vazio dão lugar à sugestão. */
function reasonFromV1(value: unknown): ReasonDraft {
  return typeof value === 'string' && value.trim() && value !== V1_DEFAULT_REASON
    ? { ...unwrittenReason, written: value }
    : unwrittenReason;
}

function reasonFrom(value: unknown): ReasonDraft {
  if (!value || typeof value !== 'object') return unwrittenReason;
  const { written, searchNote, restoring } = value as Partial<Record<keyof ReasonDraft, unknown>>;
  return {
    written: typeof written === 'string' ? written : null,
    searchNote: typeof searchNote === 'string' ? searchNote : '',
    restoring: restoring === true,
  };
}

function parse(raw: string | null): RecoveryDraft | null {
  if (!raw) return null;
  try {
    const value = JSON.parse(raw) as Partial<Record<keyof RecoveryDraft, unknown>>;
    const published = value.contractVersion === PUBLISHED_V1;
    if (
      (!published && value.contractVersion !== RECOVERY_CONTRACT_VERSION) ||
      typeof value.appraisalId !== 'string' ||
      typeof value.instanceId !== 'string' ||
      typeof value.baseRevision !== 'number' ||
      typeof value.baseHash !== 'string' ||
      typeof value.savedAt !== 'string' ||
      !value.document ||
      typeof value.document !== 'object'
    ) {
      return null;
    }
    return {
      ...(value as RecoveryDraft),
      contractVersion: RECOVERY_CONTRACT_VERSION,
      revisionReason: (published ? reasonFromV1 : reasonFrom)(value.revisionReason),
      decisionReason: typeof value.decisionReason === 'string' ? value.decisionReason : '',
      panels:
        value.panels && typeof value.panels === 'object' && !Array.isArray(value.panels)
          ? (value.panels as RecoveryContent['panels'])
          : {},
    };
  } catch {
    return null;
  }
}

const expired = (draft: RecoveryDraft, now: Date) =>
  now.getTime() - Date.parse(draft.savedAt) > RECOVERY_RETENTION_MS;

function isQuota(error: unknown) {
  return (
    error instanceof DOMException &&
    (error.name === 'QuotaExceededError' || error.name === 'NS_ERROR_DOM_QUOTA_REACHED')
  );
}

/**
 * Adaptador sobre a Web Storage da janela. A gravação síncrona permite preservar a última
 * edição também no fechamento da janela, quando nenhuma chamada assíncrona tem garantia.
 * Falhas de acesso ou quota viram estados explícitos; a cópia em memória não é tocada.
 */
export function webRecoveryStore(storage: () => Storage | null = defaultStorage): RecoveryStore {
  const keysOf = (target: Storage, appraisalId: string) => {
    const prefixes = prefixesOf(appraisalId);
    const keys: string[] = [];
    for (let index = 0; index < target.length; index += 1) {
      const key = target.key(index);
      if (key && prefixes.some(prefix => key.startsWith(prefix))) keys.push(key);
    }
    return keys;
  };
  return {
    save(draft) {
      try {
        const target = storage();
        if (!target) return { ok: false, reason: 'unavailable' };
        target.setItem(keyOf(draft.appraisalId, draft.instanceId), JSON.stringify(draft));
        return { ok: true, savedAt: draft.savedAt };
      } catch (error) {
        return { ok: false, reason: isQuota(error) ? 'quota' : 'unavailable' };
      }
    },
    list(appraisalId, now = new Date()) {
      try {
        const target = storage();
        if (!target) return [];
        const drafts: RecoveryDraft[] = [];
        for (const key of keysOf(target, appraisalId)) {
          const draft = parse(target.getItem(key));
          // Ilegível, de outra avaliação ou vencido: sai do dispositivo, nunca vira revisão.
          if (!draft || draft.appraisalId !== appraisalId || expired(draft, now)) {
            target.removeItem(key);
          } else {
            drafts.push(draft);
          }
        }
        return drafts.sort((a, b) => b.savedAt.localeCompare(a.savedAt));
      } catch {
        return [];
      }
    },
    remove(appraisalId, instanceId) {
      try {
        const target = storage();
        for (const prefix of prefixesOf(appraisalId)) target?.removeItem(`${prefix}${instanceId}`);
      } catch {
        // Armazenamento recusado: não há o que remover.
      }
    },
    removeAppraisal(appraisalId) {
      try {
        const target = storage();
        if (!target) return;
        for (const key of keysOf(target, appraisalId)) target.removeItem(key);
      } catch {
        // Armazenamento recusado: não há o que remover.
      }
    },
    isRecoveryKey(key, appraisalId) {
      return key === null || prefixesOf(appraisalId).some(prefix => key.startsWith(prefix));
    },
  };
}

function defaultStorage(): Storage | null {
  return typeof window === 'undefined' ? null : window.localStorage;
}

/**
 * Identidade de escrita de uma sessão de edição (uma abertura da avaliação numa janela). Cada
 * sessão grava só a sua chave: um rascunho preservado antes nunca é regravado por edição nova.
 */
export const newEditSessionId = (): string => crypto.randomUUID();
