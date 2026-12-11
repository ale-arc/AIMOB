import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { fireEvent, render, screen, within } from '@testing-library/react';
import { Schema } from 'effect';
import {
  incomeCapitalizationSchema,
  incomeCapitalizationValuationSchema,
  type IncomeCapitalization,
  type RuntimeAppraisal,
} from '@aimob/contracts';
import { expect, it } from '#test';
import fixtures from '../../../../protocols/ipc/0.1.0/wire-fixtures.json';
import { createMemoryClient } from '../client';
import { newDocument } from './document';
import {
  IncomeCapitalizationEditor,
  IncomeCapitalizationRead,
  IncomeCapitalizationView,
} from './IncomeCapitalization';
import { newIncomeCapitalization, nextId } from './income-capitalization';

const valuation = Schema.decodeUnknownSync(incomeCapitalizationValuationSchema)(
  fixtures.responses.incomeCapitalization,
);

it('mostra a formação, o valor aproximado e todas as recusas do núcleo', () => {
  render(<IncomeCapitalizationView valuation={valuation} />);
  const formation = screen.getByRole('table', { name: 'Formação da renda líquida mensal' });
  expect(formation).toHaveTextContent('-160,01');
  expect(formation).toHaveTextContent('2.840,00');
  expect(screen.getByText(/Valor capitalizado/)).toHaveTextContent('486.856,29');
  expect(screen.getByText(/Valor capitalizado/)).toHaveTextContent('oito casas');
  const refusals = within(screen.getByRole('list', { name: 'Recusas de adoção' }));
  expect(refusals.getByText(/estabilização da renda não demonstrada/)).toBeVisible();
  expect(refusals.getByText(/sem qualificação executável/)).toBeVisible();
  expect(screen.getByText(/Premissas pendentes: vacancy, stabilization/)).toBeVisible();
});

it('declara a capitalização na data-base do caso e liga a recuperação à despesa deduzida', () => {
  const document = newDocument(true);
  let value: IncomeCapitalization | undefined;
  const view = render(
    <IncomeCapitalizationEditor
      value={value}
      document={document}
      disabled={false}
      onChange={next => (value = next)}
      onRemove={() => (value = undefined)}
    />,
  );
  const rerender = () =>
    view.rerender(
      <IncomeCapitalizationEditor
        value={value}
        document={document}
        disabled={false}
        onChange={next => (value = next)}
        onRemove={() => (value = undefined)}
      />,
    );
  fireEvent.click(screen.getByRole('button', { name: 'Declarar capitalização da renda' }));
  expect(value).toEqual(newIncomeCapitalization(document.baseDate));
  expect(() => Schema.decodeUnknownSync(incomeCapitalizationSchema)(value)).not.toThrow();
  rerender();
  expect(screen.queryByRole('button', { name: 'Acrescentar recuperação' })).toBeNull();

  fireEvent.change(screen.getByRole('combobox', { name: 'Regime da renda e da taxa' }), {
    target: { value: 'nominal' },
  });
  expect(value?.capitalizationRate.regime).toBe('nominal');
  rerender();
  fireEvent.click(screen.getByRole('button', { name: 'Acrescentar despesa' }));
  expect(value?.income.expenses.map(expense => expense.id)).toEqual(['despesa-1']);
  rerender();
  fireEvent.click(screen.getByRole('button', { name: 'Acrescentar recuperação' }));
  expect(value?.income.recoveries[0]?.expenseId).toBe('despesa-1');
  rerender();

  const expense = screen.getByRole('group', { name: 'Despesa despesa-1' });
  fireEvent.change(within(expense).getByRole('combobox', { name: 'Quem suporta' }), {
    target: { value: 'tenant' },
  });
  expect(value?.income.expenses[0]?.includedInNetIncome).toBe(false);
  rerender();
  fireEvent.click(screen.getByRole('button', { name: 'Retirar despesa despesa-1' }));
  expect(value?.income.expenses).toEqual([]);
  expect(value?.income.recoveries).toEqual([]);
});

it('gera identificadores livres mesmo depois de retiradas', () => {
  expect(nextId('despesa', [{ id: 'despesa-2' }])).toBe('despesa-3');
  expect(nextId('despesa', [{ id: 'despesa-1' }, { id: 'despesa-3' }])).toBe('despesa-4');
});

it('capitaliza a revisão confirmada só quando pedido', async () => {
  let calls = 0;
  const client = createMemoryClient({
    overrides: {
      incomeCapitalization: async () => {
        calls += 1;
        return valuation;
      },
    },
  });
  const document = {
    ...newDocument(true),
    incomeCapitalization: newIncomeCapitalization('2026-11-21'),
  };
  const appraisal = {
    id: '00000000-0000-4000-8000-000000000003',
    revision: 3,
    document,
    documentHash: '0'.repeat(64),
    updatedAt: '2026-12-11T00:00:00Z',
  } as RuntimeAppraisal;
  render(
    <QueryClientProvider client={new QueryClient()}>
      <IncomeCapitalizationRead client={client} appraisal={appraisal} dirty={false} />
    </QueryClientProvider>,
  );
  expect(calls).toBe(0);
  fireEvent.click(screen.getByRole('button', { name: 'Capitalizar a renda da revisão 3' }));
  expect(await screen.findByRole('region', { name: 'Capitalização da renda' })).toBeVisible();
  expect(calls).toBe(1);
});

it('o cliente em memória não inventa capitalização sem núcleo', async () => {
  await expect(createMemoryClient().incomeCapitalization('x', 1)).rejects.toThrow(/indisponível/);
});
