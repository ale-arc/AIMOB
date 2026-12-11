import { describe, expect, it, vi } from '#test';
import fixtures from '../../../../protocols/ipc/0.1.0/wire-fixtures.json';
import { AimobClientError, createTauriClient, type SearchProgress } from './index';

const appraisalId = 'c66b1bb0-e69c-40c1-974f-af4c116ae59d';
const execution = (fixtures.responses as Record<string, unknown>).execution;

describe('TauriClient na busca de modelos', () => {
  it('abre o canal, repassa só o progresso do contrato e decodifica a execução', async () => {
    let deliver: (message: unknown) => void = () => {};
    const channel = { channel: 'onProgress' };
    const openChannel = vi.fn((onMessage: (message: unknown) => void) => {
      deliver = onMessage;
      return channel;
    });
    const invoker = vi.fn(async (command: string) => {
      if (command !== 'run_model_search') return null;
      deliver({ evaluated: 0, planned: 4 });
      deliver({ evaluated: 'dois', planned: 4 });
      deliver({ evaluated: 4, planned: 4 });
      return execution;
    });
    const seen: SearchProgress[] = [];

    const result = await createTauriClient(invoker, openChannel).runModelSearch(
      appraisalId,
      3,
      progress => seen.push(progress),
    );

    expect(invoker).toHaveBeenCalledWith('run_model_search', {
      appraisalId,
      expectedRevision: 3,
      onProgress: channel,
    });
    expect(seen).toEqual([
      { evaluated: 0, planned: 4 },
      { evaluated: 4, planned: 4 },
    ]);
    expect(result.id).toBe((execution as { id: string }).id);
  });

  it('cancela pela avaliação e devolve a recusa cancelled como AimobClientError', async () => {
    const invoker = vi.fn(async (command: string) => {
      if (command === 'cancel_execution') return true;
      throw { code: 'cancelled', message: 'Execução cancelada; nada foi gravado.' };
    });
    const client = createTauriClient(invoker, () => ({}));

    expect(await client.cancelExecution(appraisalId)).toBe(true);
    expect(invoker).toHaveBeenCalledWith('cancel_execution', { appraisalId });

    const caught = await client.runModelSearch(appraisalId, 1, () => {}).catch(error => error);
    expect(caught).toBeInstanceOf(AimobClientError);
    expect((caught as AimobClientError).code).toBe('cancelled');
  });
});
