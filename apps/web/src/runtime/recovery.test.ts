import { beforeEach, describe, expect, it } from '#test';
import { newDocument } from './document';
import {
  RECOVERY_RETENTION_MS,
  recoveryDraft,
  webRecoveryStore,
  type RecoveryDraft,
} from './recovery';
import { unwrittenReason } from './workbench/revision-reason';

const appraisalId = 'c66b1bb0-e69c-40c1-974f-af4c116ae59d';
const now = new Date('2026-12-10T12:00:00Z');

function draft(instanceId: string, at = now): RecoveryDraft {
  return recoveryDraft(
    { appraisalId, instanceId, baseRevision: 2, baseHash: 'hash-2' },
    { document: newDocument(true), revisionReason: { ...unwrittenReason, written: 'Ajuste.' }, decisionReason: 'Fundamento.', panels: {} },
    at,
  );
}

describe('recuperação local', () => {
  beforeEach(() => window.localStorage.clear());

  it('guarda cada janela separadamente, sem última gravação vencendo', () => {
    const store = webRecoveryStore();
    expect(store.save(draft('janela-a'))).toEqual({ ok: true, savedAt: now.toISOString() });
    store.save(draft('janela-b', new Date(now.getTime() + 1000)));

    expect(store.list(appraisalId, now).map(item => item.instanceId)).toEqual([
      'janela-b',
      'janela-a',
    ]);
    store.remove(appraisalId, 'janela-b');
    expect(store.list(appraisalId, now).map(item => item.instanceId)).toEqual(['janela-a']);
  });

  it('declara a base de origem e grava só os campos do contrato', () => {
    const store = webRecoveryStore();
    const polluted = {
      ...draft('janela-a'),
      token: 'segredo',
      password: 'segredo',
      cookie: 'segredo',
      authorization: 'Bearer segredo',
      downloadUrl: 'https://exemplo.invalid/temp',
    };
    const clean = recoveryDraft(polluted, polluted, now);
    store.save(clean);

    const raw = window.localStorage.getItem(window.localStorage.key(0)!)!;
    expect(Object.keys(JSON.parse(raw)).sort()).toEqual(
      [
        'appraisalId',
        'baseHash',
        'baseRevision',
        'contractVersion',
        'decisionReason',
        'document',
        'instanceId',
        'panels',
        'revisionReason',
        'savedAt',
      ].sort(),
    );
    expect(raw).not.toMatch(/segredo|Bearer|exemplo\.invalid/);
    expect(store.list(appraisalId, now)[0]).toMatchObject({ baseRevision: 2, baseHash: 'hash-2' });
  });

  it('expira após o prazo pelo relógio, sem tocar em outras avaliações', () => {
    const store = webRecoveryStore();
    store.save(draft('janela-a'));
    window.localStorage.setItem('outra-chave', 'preservada');

    const later = new Date(now.getTime() + RECOVERY_RETENTION_MS + 1);
    expect(store.list(appraisalId, new Date(now.getTime() + RECOVERY_RETENTION_MS))).toHaveLength(1);
    expect(store.list(appraisalId, later)).toEqual([]);
    expect(window.localStorage.getItem('outra-chave')).toBe('preservada');
  });

  it('descarta rascunho ilegível ou de contrato incompatível', () => {
    const store = webRecoveryStore();
    window.localStorage.setItem(`aimob.recovery.v2:${appraisalId}:x`, '{quebrado');
    window.localStorage.setItem(
      `aimob.recovery.v2:${appraisalId}:y`,
      JSON.stringify({ ...draft('y'), contractVersion: 99 }),
    );
    expect(store.list(appraisalId, now)).toEqual([]);
    expect(window.localStorage.length).toBe(0);
  });

  it('lê o rascunho da v0.1.0 e troca só o texto padrão pela sugestão', () => {
    const store = webRecoveryStore();
    const published = (instanceId: string, revisionReason: string) =>
      window.localStorage.setItem(
        `aimob.recovery.v1:${appraisalId}:${instanceId}`,
        JSON.stringify({ ...draft(instanceId), contractVersion: 1, revisionReason }),
      );
    published('padrao', 'Atualização dos dados da avaliação.');
    published('vazio', '');
    published('escrito', 'Área conferida na matrícula.');

    const read = Object.fromEntries(
      store.list(appraisalId, now).map(item => [item.instanceId, item.revisionReason]),
    );
    expect(read).toEqual({
      padrao: unwrittenReason,
      vazio: unwrittenReason,
      escrito: { ...unwrittenReason, written: 'Área conferida na matrícula.' },
    });
    store.remove(appraisalId, 'escrito');
    expect(store.list(appraisalId, now)).toHaveLength(2);
    store.removeAppraisal(appraisalId);
    expect(window.localStorage.length).toBe(0);
  });

  it('remove todos os rascunhos de uma avaliação excluída', () => {
    const store = webRecoveryStore();
    store.save(draft('janela-a'));
    store.save(draft('janela-b'));
    store.removeAppraisal(appraisalId);
    expect(store.list(appraisalId, now)).toEqual([]);
  });

  it('informa quota esgotada e armazenamento recusado como estados explícitos', () => {
    const full = {
      setItem() {
        throw new DOMException('cheio', 'QuotaExceededError');
      },
    } as unknown as Storage;
    expect(webRecoveryStore(() => full).save(draft('a'))).toEqual({ ok: false, reason: 'quota' });

    const refused = webRecoveryStore(() => {
      throw new DOMException('negado', 'SecurityError');
    });
    expect(refused.save(draft('a'))).toEqual({ ok: false, reason: 'unavailable' });
    expect(refused.list(appraisalId, now)).toEqual([]);
    expect(webRecoveryStore(() => null).save(draft('a'))).toEqual({ ok: false, reason: 'unavailable' });
  });
});
