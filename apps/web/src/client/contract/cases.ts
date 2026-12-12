import type { RuntimeAppraisalListItem } from '@aimob/contracts';
import { newDocument } from '../../runtime/document';
import { AimobClientError, type AimobClient } from '../types';

/**
 * Behavioral contract of `AimobClient` (#809): what the UI may rely on from any implementation.
 * The cases run under Vitest against the `MemoryAimobClient` (`describeAimobClientContract`) and
 * under `bun run test:e2e` against the `TauriClient` of the packaged app, so the fake cannot
 * drift from the core without one of the two failing.
 *
 * The cases share no state and delete every appraisal they create: in the end-to-end run they
 * share the app with the journey's own case. Only the runtime-neutral `Error` is used, because
 * the end-to-end script runs outside Vitest.
 */
export interface AimobClientContractCase {
  readonly name: string;
  readonly run: (client: AimobClient) => Promise<void>;
}

const JUSTIFICATION = 'Revisão do contrato de comportamento do cliente.';

/** Identidade de um item da listagem, conferido ou incidente de integridade. */
function listedId(item: RuntimeAppraisalListItem): string {
  return item.kind === 'verified' ? item.appraisal.id : item.appraisalId;
}

function check(condition: boolean, message: string): asserts condition {
  if (!condition) throw new Error(`Contrato do AimobClient: ${message}`);
}

async function rejectsWith(action: Promise<unknown>, code: string, what: string): Promise<void> {
  try {
    await action;
  } catch (error) {
    check(
      error instanceof AimobClientError && error.code === code,
      `${what}: esperado erro "${code}", veio ${error instanceof AimobClientError ? `"${error.code}"` : String(error)}`,
    );
    return;
  }
  check(false, `${what}: esperado erro "${code}", a operação foi aceita`);
}

/** Runs `body` over fresh appraisals and deletes whichever still exist afterwards. */
async function withCases(
  client: AimobClient,
  count: number,
  body: (ids: string[]) => Promise<void>,
): Promise<void> {
  const ids: string[] = [];
  try {
    for (let index = 0; index < count; index += 1) {
      const document = { ...newDocument(true), title: `Contrato ${index + 1}` };
      ids.push((await client.createAppraisal(document)).id);
    }
    await body(ids);
  } finally {
    for (const id of ids) {
      await client.deleteAppraisal(id).catch(() => undefined);
    }
  }
}

async function revise(client: AimobClient, id: string, title: string) {
  const current = await client.getAppraisal(id);
  return client.updateAppraisal(id, current.revision, { ...current.document, title }, JUSTIFICATION);
}

export const aimobClientContractCases: readonly AimobClientContractCase[] = [
  {
    name: 'salvar sobre revisão que não é a atual é conflito e não grava nada',
    run: client =>
      withCases(client, 1, async ([id]) => {
        const revised = await revise(client, id!, 'Revisada');
        check(revised.revision === 2, `revisão ${revised.revision} depois da primeira gravação`);

        const document = { ...revised.document, title: 'Concorrente' };
        await rejectsWith(client.updateAppraisal(id!, 1, document, JUSTIFICATION), 'conflict', 'revisão velha');
        await rejectsWith(client.updateAppraisal(id!, 3, document, JUSTIFICATION), 'conflict', 'revisão adiante');

        const current = await client.getAppraisal(id!);
        check(current.revision === 2, `a recusa deixou a revisão ${current.revision}`);
        check(current.documentHash === revised.documentHash, 'a recusa trocou o documento');
        check(current.document.title === 'Revisada', 'a recusa trocou o título');
        const history = await client.listAppraisalHistory(id!);
        check(history.length === 2, `a recusa deixou ${history.length} revisões no histórico`);
      }),
  },
  {
    name: 'calcular sobre revisão que não é a atual é conflito e não registra execução',
    run: client =>
      withCases(client, 1, async ([id]) => {
        await revise(client, id!, 'Revisada');
        await rejectsWith(client.runMethod(id!, 'regression', 1), 'conflict', 'cálculo sobre revisão velha');
        const executions = await client.listExecutions(id!);
        check(executions.length === 0, `a recusa registrou ${executions.length} execuções`);
      }),
  },
  {
    name: 'avaliação inexistente não é encontrada em nenhuma leitura',
    run: async client => {
      const missing = crypto.randomUUID();
      await rejectsWith(client.getAppraisal(missing), 'not_found', 'leitura');
      await rejectsWith(client.listAppraisalHistory(missing), 'not_found', 'histórico');
      await rejectsWith(client.appraisalDeletionImpact(missing), 'not_found', 'impacto da exclusão');
      await rejectsWith(client.deleteAppraisal(missing), 'not_found', 'exclusão');
      const document = newDocument(true);
      await rejectsWith(client.updateAppraisal(missing, 1, document, JUSTIFICATION), 'not_found', 'gravação');
    },
  },
  {
    name: 'histórico e lista vêm do mais recente para o mais antigo',
    run: client =>
      withCases(client, 2, async ([older, newer]) => {
        const order = async () =>
          (await client.listAppraisals()).map(listedId).filter(id => id === older || id === newer);
        check((await order()).join() === [newer, older].join(), 'a lista não começa pela mais nova');

        await revise(client, older!, 'Mais antiga, revista');
        check(
          (await order()).join() === [older, newer].join(),
          'a lista não segue a última atualização',
        );
        const revisions = (await client.listAppraisalHistory(older!)).map(item => item.revision);
        check(revisions.join() === '2,1', `histórico na ordem ${revisions.join()}`);
      }),
  },
  {
    name: 'exclusão remove exatamente o impacto anunciado e preserva os outros casos',
    run: client =>
      withCases(client, 2, async ([doomed, kept]) => {
        const revised = await revise(client, doomed!, 'Revisada');
        await client.runMethod(doomed!, 'regression', revised.revision);

        const impact = await client.appraisalDeletionImpact(doomed!);
        const counted = [
          impact.revisions,
          impact.executions,
          impact.framingReviews,
          impact.decisions,
          impact.reports,
          impact.reportPdfs,
        ].join();
        check(counted === '2,1,0,0,0,0', `impacto anunciado ${counted}`);

        await client.deleteAppraisal(doomed!);
        await rejectsWith(client.getAppraisal(doomed!), 'not_found', 'caso excluído');
        await rejectsWith(client.listAppraisalHistory(doomed!), 'not_found', 'histórico do caso excluído');
        await rejectsWith(client.appraisalDeletionImpact(doomed!), 'not_found', 'impacto do caso excluído');
        await rejectsWith(client.deleteAppraisal(doomed!), 'not_found', 'segunda exclusão');
        const listed = (await client.listAppraisals()).map(listedId);
        check(!listed.includes(doomed!), 'o caso excluído continua na lista');
        check(listed.includes(kept!), 'a exclusão levou outro caso');
        const other = await client.appraisalDeletionImpact(kept!);
        check(other.revisions === 1, `o outro caso ficou com ${other.revisions} revisões`);
      }),
  },
  {
    name: 'preferência de atualização persiste e só se instala a versão anunciada',
    run: async client => {
      const original = await client.getUpdatePreferences();
      try {
        const flipped = { checkOnStartup: !original.checkOnStartup };
        const saved = await client.saveUpdatePreferences(flipped);
        check(saved.checkOnStartup === flipped.checkOnStartup, 'a gravação devolveu outro valor');
        const read = await client.getUpdatePreferences();
        check(read.checkOnStartup === flipped.checkOnStartup, 'a preferência não persistiu');
      } finally {
        await client.saveUpdatePreferences(original);
      }
      await rejectsWith(client.installUpdate('999.0.0'), 'conflict', 'versão nunca anunciada');
    },
  },
  {
    name: 'preferência de backup periódico persiste',
    run: async client => {
      const { preferences: original } = await client.getPeriodicBackup();
      try {
        const changed = { ...original, enabled: !original.enabled, keep: original.keep + 1 };
        const saved = await client.savePeriodicBackupPreferences(changed);
        const read = await client.getPeriodicBackup();
        for (const { preferences } of [saved, read]) {
          check(preferences.enabled === changed.enabled, 'ligado ou desligado não persistiu');
          check(preferences.keep === changed.keep, 'a quantidade a manter não persistiu');
        }
      } finally {
        await client.savePeriodicBackupPreferences(original);
      }
    },
  },
];
