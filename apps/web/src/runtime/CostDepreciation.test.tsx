import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { fireEvent, render, screen, within } from '@testing-library/react';
import { Schema } from 'effect';
import {
  costCompositionSchema,
  costDepreciationSchema,
  costReeditionSchema,
  type CostDepreciation,
  type RuntimeAppraisal,
  type RuntimeDocument,
} from '@aimob/contracts';
import { expect, it } from '#test';
import fixtures from '../../../../protocols/ipc/0.1.0/wire-fixtures.json';
import { createMemoryClient } from '../client';
import { newDocument } from './document';
import { CostDepreciationEditor, CostReeditionRead, CostReeditionView } from './CostDepreciation';
import { newCostDepreciation } from './cost-depreciation';

const reedition = Schema.decodeUnknownSync(costReeditionSchema)(fixtures.responses.costReedition);

it('mostra R, VR, D, perda, CB, a Tabela 7 e todas as recusas do núcleo', () => {
  render(<CostReeditionView reedition={reedition} />);
  const table = screen.getByRole('table', { name: /sem terreno/ });
  expect(table).toHaveTextContent('226.800,00');
  expect(table).toHaveTextContent('VR 26.800,00, D 200.000,00, d 0,2');
  expect(table).toHaveTextContent('40.000,00');
  expect(table).toHaveTextContent('186.800,00');
  expect(screen.getByText(/grau candidato II \(6 pontos declarados\)/)).toBeVisible();
  const refusals = within(screen.getByRole('list', { name: 'Recusas de adoção' }));
  expect(refusals.getByText(/fontes de custo do caso sem qualificação/)).toBeVisible();
  expect(refusals.getByText(/a reprodução tem pendência/)).toBeVisible();
});

function withComposition(): RuntimeDocument {
  const document = newDocument(true);
  const composition = Schema.decodeUnknownSync(costCompositionSchema)({
    currency: 'BRL',
    baseDate: document.baseDate,
    sources: [],
    components: [
      {
        method: 'budget',
        id: 'casa',
        designation: 'Casa',
        scopeKeys: ['alvenaria'],
        lines: [],
        incidence: { state: 'pending', statement: 'A declarar.' },
        coverage: [],
      },
      {
        method: 'budget',
        id: 'muro',
        designation: 'Muro',
        scopeKeys: ['muro'],
        lines: [],
        incidence: { state: 'pending', statement: 'A declarar.' },
        coverage: [],
      },
    ],
  });
  return { ...document, costComposition: composition };
}

function editor(document: RuntimeDocument) {
  let value: CostDepreciation | undefined;
  const element = () => (
    <CostDepreciationEditor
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

it('pede a composição do custo antes da depreciação', () => {
  editor(newDocument(true));
  expect(screen.getByText(/declare antes a composição do custo/)).toBeVisible();
  expect(screen.queryByRole('button', { name: /Declarar a depreciação/ })).toBeNull();
});

it('declara um tratamento pendente por benfeitoria, sem zero nem terreno', () => {
  const document = withComposition();
  const draft = editor(document);
  fireEvent.click(screen.getByRole('button', { name: 'Declarar a depreciação das benfeitorias' }));
  const value = draft.value()!;
  expect(value).toEqual(newCostDepreciation(document.costComposition!));
  expect(value.treatments.map(item => item.componentIds)).toEqual([['casa'], ['muro']]);
  const approach = value.treatments[0]!.approach;
  expect(approach.method === 'documented_coefficient' && approach.residual.amount.state).toBe('pending');
  expect(value.foundation.items.map(item => item.state)).toEqual(['pending', 'pending', 'pending']);
  expect(() => Schema.decodeUnknownSync(costDepreciationSchema)(value)).not.toThrow();
  expect(JSON.stringify(value)).not.toMatch(/land|terreno/i);
});

it('troca a via para analítica e mapeia a recomposição ao escopo do tratamento', () => {
  const draft = editor(withComposition());
  fireEvent.click(screen.getByRole('button', { name: 'Declarar a depreciação das benfeitorias' }));
  draft.rerender();
  fireEvent.click(screen.getByRole('button', { name: 'Acrescentar orçamento de recomposição' }));
  draft.rerender();
  const muro = screen.getByRole('group', { name: 'Tratamento tratamento-2' });
  fireEvent.change(within(muro).getByRole('combobox', { name: 'Via' }), { target: { value: 'analytical' } });
  draft.rerender();
  const analytical = screen.getByRole('group', { name: 'Tratamento tratamento-2' });
  fireEvent.click(within(analytical).getByRole('checkbox', { name: 'recomposicao-1' }));
  const value = draft.value()!;
  const approach = value.treatments[1]!.approach;
  expect(approach.method).toBe('analytical');
  expect(approach.method === 'analytical' && approach.scopeMap).toEqual([
    {
      recompositionId: 'recomposicao-1',
      reproductionScopeKeys: ['muro'],
      basis: { state: 'pending', statement: 'Serviços da recomposição a mapear.' },
    },
  ]);
  expect(value.recompositions.map(item => item.id)).toEqual(['recomposicao-1']);
  expect(() => Schema.decodeUnknownSync(costDepreciationSchema)(value)).not.toThrow();
});

it('agrupar benfeitorias exige a homogeneidade, que deixa de ser não aplicável', () => {
  const draft = editor(withComposition());
  fireEvent.click(screen.getByRole('button', { name: 'Declarar a depreciação das benfeitorias' }));
  draft.rerender();
  const casa = screen.getByRole('group', { name: 'Tratamento tratamento-1' });
  fireEvent.click(within(within(casa).getByRole('group', { name: 'Benfeitorias depreciadas' })).getByRole('checkbox', { name: 'Muro' }));
  const treatment = draft.value()!.treatments[0]!;
  expect(treatment.componentIds).toEqual(['casa', 'muro']);
  expect(treatment.memory.homogeneity.state).toBe('pending');
});

it('consulta o custo de reedição da revisão confirmada', async () => {
  const client = createMemoryClient({ overrides: { costReedition: async () => reedition } });
  const document = { ...withComposition(), costDepreciation: newCostDepreciation(withComposition().costComposition!) };
  const appraisal = {
    id: '00000000-0000-4000-8000-000000000004',
    revision: 4,
    document,
    documentHash: '0'.repeat(64),
    updatedAt: '2026-12-11T00:00:00Z',
  } as RuntimeAppraisal;
  render(
    <QueryClientProvider client={new QueryClient()}>
      <CostReeditionRead client={client} appraisal={appraisal} dirty />
    </QueryClientProvider>,
  );
  expect(screen.getByText(/alterações não confirmadas/)).toBeVisible();
  fireEvent.click(screen.getByRole('button', { name: 'Compor o custo de reedição da revisão 4' }));
  expect(await screen.findByRole('region', { name: 'Custo de reedição' })).toBeVisible();
});

it('o cliente em memória não inventa custo de reedição sem núcleo', async () => {
  await expect(createMemoryClient().costReedition('x', 1)).rejects.toThrow(/indisponível/);
});
