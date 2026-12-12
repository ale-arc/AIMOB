import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { fireEvent, render, screen, within } from '@testing-library/react';
import { Schema } from 'effect';
import {
  incomeDcfSchema,
  incomeDcfValuationSchema,
  type IncomeDcf,
  type RuntimeAppraisal,
  type RuntimeDocument,
} from '@aimob/contracts';
import { expect, it } from '#test';
import fixtures from '../../../../protocols/ipc/0.1.0/wire-fixtures.json';
import { createMemoryClient } from '../client';
import { newDocument } from './document';
import { IncomeDcfEditor, IncomeDcfRead, IncomeDcfView } from './IncomeDcf';
import { newIncomeDcf, newResidual } from './income-dcf';
import { newIncomeSchedule } from './income-schedule';

const valuation = Schema.decodeUnknownSync(incomeDcfValuationSchema)(fixtures.responses.incomeDcf);

it('mostra fluxos descontados, residual separado, reconciliação e recusas do núcleo', () => {
  render(<IncomeDcfView valuation={valuation} />);
  const table = within(screen.getByRole('table', { name: 'Fluxos descontados' }));
  expect(table.getByRole('row', { name: /^Inicial/ })).toHaveTextContent('-1.500,01');
  const year = table.getByRole('row', { name: /^Ano 1/ });
  expect(year).toHaveTextContent('Total do ano6.400,20Não se soma6.314,83');
  expect(table.queryByRole('row', { name: /^1 / })).toBeNull();
  fireEvent.click(within(year).getByRole('button'));
  expect(table.getByRole('row', { name: /^1 / })).toHaveTextContent('3.171,56');
  expect(table.getByRole('row', { name: /^2 / })).toHaveTextContent('3.143,27');
  const residual = table.getByRole('row', { name: /^Residual/ });
  expect(residual).toHaveTextContent('meses 3 a 14');
  expect(residual).toHaveTextContent('425.999,25');
  expect(residual).toHaveTextContent('418.433,55');
  expect(screen.getByText(/Valor descontado/)).toHaveTextContent('423.248,37');
  expect(screen.getByText(/Premissas pendentes: discountRate, residual:stabilization/)).toBeVisible();
  const refusals = within(screen.getByRole('list', { name: 'Recusas de adoção do DCF' }));
  expect(refusals.getByText(/estabilização da renda posterior/)).toBeVisible();
});

function editor(document: RuntimeDocument, initial?: IncomeDcf) {
  let value = initial;
  const element = () => (
    <IncomeDcfEditor
      value={value}
      document={document}
      disabled={false}
      onChange={next => (value = next)}
      onRemove={() => (value = undefined)}
    />
  );
  const view = render(element());
  return { value: () => value, rerender: () => view.rerender(element()) };
}

it('exige o cronograma antes do DCF', () => {
  editor(newDocument(true));
  expect(screen.getByText(/declare as premissas de renda primeiro/)).toBeVisible();
  expect(screen.queryByRole('button', { name: 'Declarar fluxo de caixa descontado' })).toBeNull();
});

it('declara uma só alternativa de encerramento, com a taxa de saída no regime do cronograma', () => {
  const schedule = newIncomeSchedule('2026-11-21');
  const document = {
    ...newDocument(true),
    incomeSchedule: { ...schedule, monetaryBasis: { ...schedule.monetaryBasis, regime: 'nominal' } },
  } as RuntimeDocument;
  const state = editor(document);
  fireEvent.click(screen.getByRole('button', { name: 'Declarar fluxo de caixa descontado' }));
  expect(state.value()).toEqual(newIncomeDcf('nominal'));
  expect(() => Schema.decodeUnknownSync(incomeDcfSchema)(state.value())).not.toThrow();
  state.rerender();

  const closing = screen.getByRole('combobox', { name: 'Encerramento do horizonte' });
  fireEvent.change(closing, { target: { value: 'post_horizon_capitalization' } });
  const residual = state.value()?.residual;
  expect(residual?.kind).toBe('post_horizon_capitalization');
  if (residual?.kind !== 'post_horizon_capitalization') throw new Error('kind');
  expect(residual.exitCapitalizationRate.regime).toBe('nominal');
  expect(residual.monthlyNetIncome).toHaveLength(12);
  state.rerender();
  expect(screen.getByText(/Renda líquida dos meses 13 a 24/)).toBeVisible();

  fireEvent.change(closing, { target: { value: 'sale' } });
  state.rerender();
  fireEvent.click(screen.getByRole('button', { name: 'Acrescentar despesa de saída' }));
  const sale = state.value()?.residual;
  if (sale?.kind !== 'sale') throw new Error('kind');
  expect(sale.exitExpenses.map(expense => expense.id)).toEqual(['saida-1']);
  expect(Object.keys(sale)).not.toContain('monthlyNetIncome');
  expect(() => Schema.decodeUnknownSync(incomeDcfSchema)(state.value())).not.toThrow();
});

function exitRateEditor(rate: { value: string; period: 'monthly' | 'annual' }) {
  const residual = newResidual('post_horizon_capitalization', 'real');
  if (residual.kind !== 'post_horizon_capitalization') throw new Error('kind');
  const source = { state: 'declared' as const, statement: 'Pesquisa de mercado.' };
  const declared = { ...residual.exitCapitalizationRate, ...rate, source };
  const document = { ...newDocument(true), incomeSchedule: newIncomeSchedule('2026-11-21') };
  const state = editor(document as RuntimeDocument, {
    residual: { ...residual, exitCapitalizationRate: declared },
  });
  return {
    ...state,
    declared,
    rate: () => {
      const current = state.value()?.residual;
      if (current?.kind !== 'post_horizon_capitalization') throw new Error('kind');
      return current.exitCapitalizationRate;
    },
    fields: () => within(screen.getByRole('group', { name: 'Taxa de capitalização de saída' })),
  };
}

it('a taxa de saída é anual, sem oferecer período mensal', () => {
  const state = exitRateEditor({ value: '0.08', period: 'annual' });
  expect(state.fields().queryByRole('combobox', { name: 'Período' })).toBeNull();
  expect(state.fields().queryByRole('option', { name: 'Mensal' })).toBeNull();
  expect(state.fields().getByText(/renda líquida dos 12 meses seguintes/)).toHaveTextContent(
    'meses 13 a 24',
  );
  expect(state.fields().queryByRole('alert')).toBeNull();
  fireEvent.change(state.fields().getByRole('textbox', { name: /^Taxa efetiva anual/ }), {
    target: { value: '0.095' },
  });
  expect(state.rate()).toEqual({ ...state.declared, value: '0.095' });
});

it('o rascunho com taxa de saída mensal avisa e só troca a pedido, sem converter', () => {
  const state = exitRateEditor({ value: '0.0065', period: 'monthly' });
  expect(state.fields().getByRole('alert')).toHaveTextContent('taxa mensal (0.0065)');
  expect(state.fields().queryByRole('textbox', { name: /^Taxa efetiva/ })).toBeNull();
  expect(state.rate()).toEqual(state.declared);

  fireEvent.click(state.fields().getByRole('button', { name: 'Trocar por taxa anual' }));
  const source = { ...state.declared.source, state: 'pending' as const };
  expect(state.rate()).toEqual({ ...state.declared, period: 'annual', value: '', source });
  state.rerender();
  expect(state.fields().queryByRole('alert')).toBeNull();
  const value = state.fields().getByRole('textbox', { name: /^Taxa efetiva anual/ });
  expect(value).toBeInvalid();
  fireEvent.change(value, { target: { value: '0.08' } });
  expect(state.rate()).toEqual({ ...state.declared, period: 'annual', value: '0.08', source });
});

it('desconta a revisão confirmada só quando pedido', async () => {
  let calls = 0;
  const client = createMemoryClient({
    overrides: {
      incomeDcf: async () => {
        calls += 1;
        return valuation;
      },
    },
  });
  const document = {
    ...newDocument(true),
    incomeSchedule: newIncomeSchedule('2026-11-21'),
    incomeDcf: newIncomeDcf('real'),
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
      <IncomeDcfRead client={client} appraisal={appraisal} dirty={false} />
    </QueryClientProvider>,
  );
  expect(calls).toBe(0);
  fireEvent.click(screen.getByRole('button', { name: 'Descontar o fluxo da revisão 3' }));
  expect(await screen.findByRole('region', { name: 'Fluxo de caixa descontado' })).toBeVisible();
  expect(calls).toBe(1);
});

it('o cliente em memória não inventa DCF sem núcleo', async () => {
  await expect(createMemoryClient().incomeDcf('x', 1)).rejects.toThrow(/indisponível/);
});
