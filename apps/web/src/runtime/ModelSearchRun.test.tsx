import { act as flush, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { expect, it, vi } from '#test';
import type { RuntimeExecution } from '@aimob/contracts';
import { AimobClientError, createMemoryClient, type SearchProgress } from './api';
import { ModelSearchRun } from './ModelSearchRun';

/** Busca controlada pelo teste: emite progresso à vontade e termina ou é cancelada sob comando. */
function controlledSearch() {
  let report: (progress: SearchProgress) => void = () => {};
  let finish: (execution: RuntimeExecution) => void = () => {};
  let fail: (cause: unknown) => void = () => {};
  const cancelExecution = vi.fn(async () => {
    fail(new AimobClientError('Execução cancelada; nada foi gravado.', 'cancelled'));
    return true;
  });
  const client = createMemoryClient({
    overrides: {
      runModelSearch: (_id, _revision, onProgress) =>
        new Promise<RuntimeExecution>((resolve, reject) => {
          report = onProgress;
          finish = resolve;
          fail = reject;
        }),
      cancelExecution,
    },
  });
  return {
    client,
    cancelExecution,
    report: (progress: SearchProgress) => flush(() => report(progress)),
    finish: (execution: RuntimeExecution) => finish(execution),
  };
}

function renderRun(search: ReturnType<typeof controlledSearch>) {
  const failures: string[] = [];
  const onExecuted = vi.fn(async () => {});
  const act = async (action: () => Promise<void>) => {
    try {
      await action();
    } catch (cause) {
      failures.push(cause instanceof Error ? cause.message : String(cause));
    }
  };
  render(
    <ModelSearchRun
      client={search.client}
      appraisalId="00000000-0000-4000-8000-000000000001"
      revision={3}
      disabled={false}
      act={act}
      onExecuted={onExecuted}
    />,
  );
  return { failures, onExecuted };
}

it('mostra avaliados de orçamento e cancela sem gravar nem acusar falha', async () => {
  const search = controlledSearch();
  const { failures, onExecuted } = renderRun(search);

  fireEvent.click(screen.getByRole('button', { name: 'Buscar modelos' }));
  expect(screen.getByRole('button', { name: 'Buscar modelos' })).toBeDisabled();
  expect(screen.getByRole('status', { name: 'Progresso da busca' })).toHaveTextContent(
    'Preparando a busca',
  );

  await search.report({ evaluated: 1250, planned: 10000 });
  expect(screen.getByText('1.250 de 10.000 candidatos avaliados')).toBeVisible();
  expect(screen.getByRole('progressbar', { name: 'Candidatos avaliados' })).toHaveAttribute(
    'value',
    '1250',
  );

  fireEvent.click(screen.getByRole('button', { name: 'Cancelar busca' }));
  expect(search.cancelExecution).toHaveBeenCalledWith('00000000-0000-4000-8000-000000000001');

  await waitFor(() =>
    expect(screen.getByText(/Busca cancelada. Nada foi gravado/)).toBeVisible(),
  );
  expect(screen.queryByRole('status', { name: 'Progresso da busca' })).toBeNull();
  expect(screen.getByRole('button', { name: 'Buscar modelos' })).toBeEnabled();
  expect(onExecuted).not.toHaveBeenCalled();
  expect(failures).toEqual([]);
});

it('ao concluir, entrega a execução e recolhe o progresso', async () => {
  const search = controlledSearch();
  const { onExecuted } = renderRun(search);

  fireEvent.click(screen.getByRole('button', { name: 'Buscar modelos' }));
  await search.report({ evaluated: 4, planned: 4 });
  expect(screen.getByText('4 de 4 candidatos avaliados')).toBeVisible();
  search.finish({ id: 'execution-1' } as RuntimeExecution);

  await waitFor(() => expect(onExecuted).toHaveBeenCalledWith('execution-1'));
  await waitFor(() =>
    expect(screen.queryByRole('status', { name: 'Progresso da busca' })).toBeNull(),
  );
  expect(screen.queryByText(/Busca cancelada/)).toBeNull();
});
