import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { fireEvent, render, screen, within } from '@testing-library/react';
import { Schema } from 'effect';
import {
  incomeScheduleProjectionSchema,
  incomeScheduleSchema,
  type IncomeSchedule,
  type RuntimeAppraisal,
} from '@aimob/contracts';
import { expect, it } from '#test';
import fixtures from '../../../../protocols/ipc/0.1.0/wire-fixtures.json';
import { createMemoryClient } from '../client';
import { newDocument } from './document';
import {
  IncomeScheduleEditor,
  IncomeScheduleProjectionView,
  IncomeScheduleRead,
} from './IncomeSchedule';
import { formatExact, newIncomeSchedule } from './income-schedule';

const projection = Schema.decodeUnknownSync(incomeScheduleProjectionSchema)(
  fixtures.responses.incomeSchedule,
);

it('formata o decimal exato em pt-BR sem passar por número', () => {
  expect(formatExact('-1500.005')).toBe('-1.500,005');
  expect(formatExact('79228162514264337593543950335')).toBe('79.228.162.514.264.337.593.543.950.335');
  expect(formatExact('0.10')).toBe('0,10');
});

it('mostra instantes, expoentes e consolidação do núcleo sem habilitar adoção', () => {
  render(<IncomeScheduleProjectionView projection={projection} />);
  const flows = screen.getByRole('table', { name: 'Fluxos por instante' });
  const rows = within(flows).getAllByRole('row');
  expect(rows).toHaveLength(projection.years.length + 2);
  expect(within(rows[1]!).getByRole('rowheader')).toHaveTextContent('Inicial');
  expect(rows[1]).toHaveTextContent('-1.500,005');
  expect(rows[2]).toHaveTextContent('Ano 1: meses 1 a 2 (parcial)Total do ano6.400,26.400,20');
  fireEvent.click(within(flows).getByRole('button', { name: 'Ano 1: meses 1 a 2 (parcial)' }));
  expect(within(flows).getByRole('row', { name: /^2 / })).toHaveTextContent('2027-01-21');
  expect(screen.getByRole('table', { name: 'Consolidação anual para consulta' })).toHaveTextContent(
    '(parcial)',
  );
  expect(screen.getByText(/Premissas pendentes: discountRate/)).toBeVisible();
  expect(screen.getByText(/não habilita adoção/)).toBeVisible();
});

it('declara premissas na data-base do caso e mantém as taxas no regime dos valores', () => {
  const document = newDocument(true);
  let value: IncomeSchedule | undefined;
  const view = render(
    <IncomeScheduleEditor
      value={value}
      document={document}
      disabled={false}
      onChange={next => (value = next)}
      onRemove={() => (value = undefined)}
    />,
  );
  fireEvent.click(screen.getByRole('button', { name: 'Declarar premissas de renda' }));
  expect(value).toEqual(newIncomeSchedule(document.baseDate));
  expect(() => Schema.decodeUnknownSync(incomeScheduleSchema)(value)).not.toThrow();

  const rerender = () =>
    view.rerender(
      <IncomeScheduleEditor
        value={value}
        document={document}
        disabled={false}
        onChange={next => (value = next)}
        onRemove={() => (value = undefined)}
      />,
    );
  rerender();
  fireEvent.click(screen.getByRole('checkbox', { name: 'Declarar taxa de desconto' }));
  rerender();
  fireEvent.change(screen.getByRole('combobox', { name: 'Regime dos valores e das taxas' }), {
    target: { value: 'nominal' },
  });
  expect(value?.monetaryBasis.regime).toBe('nominal');
  expect(value?.discountRate?.regime).toBe('nominal');
  rerender();

  const rate = screen.getByRole('group', { name: 'Taxa de desconto' });
  fireEvent.change(within(rate).getByRole('textbox', { name: /Taxa efetiva/ }), {
    target: { value: '0' },
  });
  expect(value?.discountRate?.nonpositiveJustification?.state).toBe('pending');
  rerender();
  fireEvent.change(within(screen.getByRole('group', { name: 'Taxa de desconto' })).getByRole('textbox', { name: /Taxa efetiva/ }), {
    target: { value: '1e3' },
  });
  rerender();
  expect(screen.getByText(/Use decimal com ponto/)).toBeVisible();

  fireEvent.change(screen.getByRole('textbox', { name: /Fluxos do fim de cada mês/ }), {
    target: { value: '100.50\n200' },
  });
  expect(screen.getByRole('status')).toHaveTextContent('2 fluxo(s) para 12 mês(es)');
  fireEvent.blur(screen.getByRole('textbox', { name: /Fluxos do fim de cada mês/ }));
  expect(value?.monthlyFlows).toEqual(['100.50', '200']);
});

it('avisa quando a data-base do caso mudou e a adota a pedido', () => {
  const document = { ...newDocument(true), baseDate: '2026-12-31' };
  let value: IncomeSchedule | undefined = newIncomeSchedule('2026-11-21');
  render(
    <IncomeScheduleEditor
      value={value}
      document={document}
      disabled={false}
      onChange={next => (value = next)}
      onRemove={() => (value = undefined)}
    />,
  );
  expect(screen.getByRole('alert')).toHaveTextContent('O caso está em 2026-12-31');
  fireEvent.click(screen.getByRole('button', { name: 'Adotar a data-base do caso' }));
  expect(value?.monetaryBasis.baseDate).toBe('2026-12-31');
  expect(value?.monthlyFlows).toHaveLength(12);
});

it('consulta o cronograma da revisão confirmada só quando pedido', async () => {
  let calls = 0;
  const client = createMemoryClient({
    overrides: {
      incomeSchedule: async () => {
        calls += 1;
        return projection;
      },
    },
  });
  const document = { ...newDocument(true), incomeSchedule: newIncomeSchedule('2026-11-21') };
  const appraisal = {
    id: '00000000-0000-4000-8000-000000000003',
    revision: 3,
    document,
    documentHash: '0'.repeat(64),
    updatedAt: '2026-12-11T00:00:00Z',
  } as RuntimeAppraisal;
  render(
    <QueryClientProvider client={new QueryClient()}>
      <IncomeScheduleRead client={client} appraisal={appraisal} dirty />
    </QueryClientProvider>,
  );
  expect(calls).toBe(0);
  expect(screen.getByText(/alterações não confirmadas/)).toBeVisible();
  fireEvent.click(screen.getByRole('button', { name: 'Conferir cronograma da revisão 3' }));
  expect(await screen.findByRole('region', { name: 'Cronograma de renda' })).toBeVisible();
  expect(calls).toBe(1);
});

it('o cliente em memória não inventa cronograma sem núcleo', async () => {
  await expect(createMemoryClient().incomeSchedule('x', 1)).rejects.toThrow(/indisponível/);
});
