import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { fireEvent, render, screen, within } from '@testing-library/react';
import { Schema } from 'effect';
import {
  incomeScenarioReportSchema,
  incomeScenariosSchema,
  type IncomeScenarios,
  type RuntimeAppraisal,
  type RuntimeDocument,
} from '@aimob/contracts';
import { expect, it } from '#test';
import fixtures from '../../../../protocols/ipc/0.1.0/wire-fixtures.json';
import { createMemoryClient } from '../client';
import { newDocument } from './document';
import { newIncomeCapitalization } from './income-capitalization';
import { newIncomeScenarios } from './income-scenarios';
import { IncomeScenariosEditor, IncomeScenariosRead, IncomeScenariosView } from './IncomeScenarios';
import { newInvolutive } from './involutive-premises';

const report = Schema.decodeUnknownSync(incomeScenarioReportSchema)(
  fixtures.responses.incomeScenarios,
);

it('mostra os três cenários, a diferença para o base e as recusas de adoção', () => {
  render(<IncomeScenariosView report={report} />);
  const scenarios = within(screen.getByRole('table', { name: 'Cenários' }));
  expect(scenarios.getAllByRole('row')).toHaveLength(4);
  expect(scenarios.getByRole('row', { name: /^Adverso/ })).toHaveTextContent('397.485');
  const refusals = within(screen.getByRole('list', { name: 'Recusas de adoção dos cenários' }));
  expect(refusals.getByText(/contrato ainda não qualificado/)).toBeVisible();
  expect(screen.getByText(/minuta de evidência/)).toBeVisible();
});

function editor(document: RuntimeDocument) {
  let value: IncomeScenarios | undefined;
  const element = () => (
    <IncomeScenariosEditor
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

it('sem família declarada, não oferece cenários', () => {
  editor(newDocument(true));
  expect(screen.queryByRole('button', { name: 'Declarar cenários' })).toBeNull();
  expect(screen.getByText(/Declare antes/)).toBeVisible();
});

it('declara cenários só sobre famílias do caso, com sensibilidade e escolha', () => {
  const document = {
    ...newDocument(true),
    baseDate: '2026-11-21',
    incomeCapitalization: newIncomeCapitalization('2026-11-21'),
    involutive: newInvolutive('2026-11-21'),
  } as RuntimeDocument;
  const state = editor(document);
  const family = screen.getByRole('combobox', { name: 'Família' });
  expect(
    within(family)
      .getAllByRole('option')
      .map(option => option.getAttribute('value')),
  ).toEqual(['capitalization', 'involutive']);
  fireEvent.change(family, { target: { value: 'involutive' } });
  fireEvent.click(screen.getByRole('button', { name: 'Declarar cenários' }));
  expect(state.value()).toEqual(newIncomeScenarios(document, 'involutive'));
  expect(state.value()?.economicNature.kind).toBe('hypothetical_urban_land');
  state.rerender();

  fireEvent.change(screen.getByRole('combobox', { name: 'Natureza' }), {
    target: { value: 'autonomous_enterprise' },
  });
  state.rerender();
  fireEvent.click(screen.getByRole('button', { name: 'Acrescentar sensibilidade' }));
  state.rerender();
  const sensitivity = within(screen.getByRole('group', { name: 'Sensibilidade sensibilidade-1' }));
  expect(
    sensitivity
      .getByRole('combobox', { name: 'Dimensão' })
      .querySelectorAll('option'),
  ).toHaveLength(7);
  fireEvent.change(sensitivity.getByRole('combobox', { name: 'Dimensão' }), {
    target: { value: 'absorption' },
  });
  state.rerender();
  fireEvent.change(screen.getByRole('combobox', { name: 'Cenário escolhido' }), {
    target: { value: 'adverse' },
  });
  state.rerender();
  fireEvent.change(screen.getByRole('textbox', { name: 'Profissional responsável' }), {
    target: { value: 'Responsável Técnico' },
  });

  const value = state.value();
  expect(value?.economicNature.kind).toBe('autonomous_enterprise');
  expect(value?.sensitivities.map(item => [item.id, item.dimension])).toEqual([
    ['sensibilidade-1', 'absorption'],
  ]);
  expect(value?.choice).toMatchObject({
    scenario: 'adverse',
    professionalName: 'Responsável Técnico',
  });
  expect(() => Schema.decodeUnknownSync(incomeScenariosSchema)(value)).not.toThrow();
});

it('analisa os cenários da revisão confirmada só quando pedido e exporta o laudo', async () => {
  let calls = 0;
  let exports = 0;
  const client = createMemoryClient({
    overrides: {
      incomeScenarios: async () => {
        calls += 1;
        return report;
      },
      exportIncomeScenariosDocx: async () => {
        exports += 1;
        return { exported: true, path: 'C:/laudos/cenarios.docx', sha256: '1'.repeat(64), sizeBytes: 10 };
      },
    },
  });
  const document = {
    ...newDocument(true),
    involutive: newInvolutive('2026-11-21'),
  } as RuntimeDocument;
  const appraisal = {
    id: '00000000-0000-4000-8000-000000000003',
    revision: 3,
    document: { ...document, incomeScenarios: newIncomeScenarios(document, 'involutive') },
    documentHash: '0'.repeat(64),
    updatedAt: '2026-12-11T00:00:00Z',
  } as RuntimeAppraisal;
  render(
    <QueryClientProvider client={new QueryClient()}>
      <IncomeScenariosRead client={client} appraisal={appraisal} dirty={false} />
    </QueryClientProvider>,
  );
  expect(calls).toBe(0);
  fireEvent.click(screen.getByRole('button', { name: 'Analisar os cenários da revisão 3' }));
  expect(await screen.findByRole('region', { name: 'Análise dos cenários' })).toBeVisible();
  expect(calls).toBe(1);
  fireEvent.click(screen.getByRole('button', { name: 'Exportar o laudo de cenários (DOCX)' }));
  expect(await screen.findByText(/cenarios\.docx/)).toBeVisible();
  expect(exports).toBe(1);
});

it('o cliente em memória não inventa cenários sem núcleo', async () => {
  await expect(createMemoryClient().incomeScenarios('x', 1)).rejects.toThrow(/indisponíve/);
});
