import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { fireEvent, render, screen, within } from '@testing-library/react';
import { Schema } from 'effect';
import {
  costEvolutiveSchema,
  evolutiveAdoptedDecisionSchema,
  evolutiveReportSchema,
  type CostEvolutive,
  type RuntimeAppraisal,
  type RuntimeDocument,
} from '@aimob/contracts';
import { expect, it } from '#test';
import fixtures from '../../../../protocols/ipc/0.1.0/wire-fixtures.json';
import { createMemoryClient, type AimobClient } from '../client';
import { newDocument } from './document';
import { CostEvolutiveEditor, CostEvolutiveRead, CostEvolutiveView } from './CostEvolutive';
import {
  newCostEvolutive,
  newExternalLand,
  nextScenario,
  withFactorAmount,
  withFactorNature,
} from './cost-evolutive';

const report = Schema.decodeUnknownSync(evolutiveReportSchema)(fixtures.responses.costEvolutive);
const decision = Schema.decodeUnknownSync(Schema.Array(evolutiveAdoptedDecisionSchema))(
  fixtures.variants.landDecisions[0],
)[0]!;
const document: RuntimeDocument = { ...newDocument(true), baseDate: '2026-11-21' };

function editor(client: AimobClient = createMemoryClient()) {
  let value: CostEvolutive | undefined;
  const queries = new QueryClient();
  const element = () => (
    <QueryClientProvider client={queries}>
      <CostEvolutiveEditor
        value={value}
        document={document}
        client={client}
        disabled={false}
        onChange={next => (value = next)}
        onRemove={() => (value = undefined)}
      />
    </QueryClientProvider>
  );
  const view = render(element());
  return {
    value: () => value!,
    /** Executa a ação e mostra o rascunho que ela deixou. */
    act(action: () => void) {
      action();
      view.rerender(element());
    },
  };
}

const group = (name: string) => within(screen.getByRole('group', { name }));
const click = (name: string) => fireEvent.click(screen.getByRole('button', { name }));

it('mostra VT, CB, FC, VI, a comparação, a Tabela 11 e todas as recusas do núcleo', () => {
  render(<CostEvolutiveView report={report} />);
  const [, first, second] = within(screen.getByRole('table', { name: /Cenários do evolutivo/ })).getAllByRole('row');
  for (const text of ['309.000,00', '186.800,00', '495.800,00', '1,05', '520.590,00', 'é a referência']) {
    expect(first).toHaveTextContent(text);
  }
  expect(second).toHaveTextContent('446.220,00');
  expect(second).toHaveTextContent('-74.370,00 (muda fator de comercialização)');
  expect(screen.getAllByText(/grau candidato II \(6 pontos declarados\)/)).toHaveLength(2);
  const adoption = within(screen.getByRole('list', { name: 'Recusas de adoção do evolutivo' }));
  expect(adoption.getByText(/o cenário escolhido tem recusas/)).toBeVisible();
  expect(screen.getByText(/minuta de evidência/)).toBeVisible();
});

it('começa pelo laudo externo do terreno, com tudo pendente e nada em zero', () => {
  const draft = editor();
  draft.act(() => click('Usar laudo externo do terreno'));
  const value = draft.value();
  expect(value).toEqual(newCostEvolutive(newExternalLand([], '2026-11-21')));
  expect(value.scenarios[0]?.commercialFactor.amount.state).toBe('pending');
  expect(value.lands[0]?.compatibility.map(item => item.state)).toEqual(Array(6).fill('pending'));
  expect(() => Schema.decodeUnknownSync(costEvolutiveSchema)(value)).not.toThrow();
  expect(screen.getByText(/Sem a evidência do laudo anexada/)).toBeVisible();
  expect(screen.getByText(/Declare a composição do custo e a depreciação do caso/)).toBeVisible();
});

it('o terreno pelo involutivo exige a impossibilidade do comparativo', () => {
  const draft = editor();
  draft.act(() => click('Usar laudo externo do terreno'));
  const method = (value: string) =>
    draft.act(() =>
      fireEvent.change(screen.getByRole('combobox', { name: 'Método do terreno' }), { target: { value } }),
    );
  method('involutive');
  expect(screen.getByRole('group', { name: 'Impossibilidade do comparativo' })).toBeVisible();
  method('market_comparison');
  expect(JSON.stringify(draft.value())).not.toContain('comparativeImpossibility');
});

it('laudo de outra data-base pede a atualização, que sai quando as datas voltam a coincidir', () => {
  const draft = editor();
  draft.act(() => click('Usar laudo externo do terreno'));
  const date = (value: string) =>
    draft.act(() => fireEvent.change(screen.getByLabelText('Data-base do laudo'), { target: { value } }));
  date('2026-05-21');
  draft.act(() => click('Declarar a atualização do valor'));
  expect(draft.value().lands[0]?.update?.updatedValue.state).toBe('pending');
  date('2026-11-21');
  expect(screen.getByText(/já está na data-base do caso/)).toBeVisible();
  draft.act(() => click('Retirar a atualização'));
  expect(draft.value().lands[0]).not.toHaveProperty('update');
});

it('usa como terreno a decisão adotada nesta base, com os selos dela', async () => {
  const draft = editor(createMemoryClient({ overrides: { listLandDecisions: async () => [decision] } }));
  draft.act(() => click('Buscar terrenos adotados nesta base'));
  const use = await screen.findByRole('button', { name: 'Usar Lote 1 como terreno' });
  draft.act(() => fireEvent.click(use));
  expect(draft.value().lands[0]?.origin).toEqual({ kind: 'internal', decision });
});

it('sem decisão de valor total, diz por que não há terreno interno', async () => {
  editor(createMemoryClient({ overrides: { listLandDecisions: async () => [] } }));
  click('Buscar terrenos adotados nesta base');
  expect(await screen.findByText(/Valor unitário não é convertido/)).toBeVisible();
});

it('o fator inferido leva estudo com o mesmo resultado; os outros não levam', () => {
  const { commercialFactor } = newCostEvolutive(newExternalLand([], '2026-11-21')).scenarios[0]!;
  const inferred = withFactorNature(commercialFactor, 'inferred', '2026-11-21');
  const amount = { state: 'declared', value: '1.05' } as const;
  const priced = withFactorAmount(inferred, amount);
  expect([priced.amount, priced.study?.result]).toEqual([amount, amount]);
  expect(withFactorNature(priced, 'arbitrated', '2026-11-21')).not.toHaveProperty('study');
});

it('cenário novo parte do primeiro; retirar o escolhido desfaz a escolha', () => {
  const draft = editor();
  draft.act(() => click('Usar laudo externo do terreno'));
  const first = draft.value();
  draft.act(() => click('Acrescentar cenário'));
  expect(draft.value().scenarios[1]).toEqual(nextScenario(first));
  draft.act(() =>
    fireEvent.change(screen.getByRole('combobox', { name: 'Cenário escolhido' }), {
      target: { value: 'cenario-2' },
    }),
  );
  expect(draft.value().choice?.scenarioId).toBe('cenario-2');
  expect(() => Schema.decodeUnknownSync(costEvolutiveSchema)(draft.value())).not.toThrow();
  draft.act(() => fireEvent.click(group('Cenário cenario-2').getByRole('button', { name: 'Retirar cenário' })));
  expect(draft.value()).not.toHaveProperty('choice');
  expect(screen.queryByRole('button', { name: 'Retirar cenário' })).toBeNull();
});

it('benfeitorias próprias do cenário usam os editores da composição e da depreciação', () => {
  const draft = editor();
  draft.act(() => click('Usar laudo externo do terreno'));
  draft.act(() =>
    fireEvent.change(screen.getByRole('combobox', { name: 'Benfeitorias' }), { target: { value: 'own' } }),
  );
  const { improvements } = draft.value().scenarios[0]!;
  expect(improvements.kind === 'own' && improvements.composition.baseDate).toBe('2026-11-21');
  expect(() => Schema.decodeUnknownSync(costEvolutiveSchema)(draft.value())).not.toThrow();
  draft.act(() =>
    fireEvent.click(screen.getByRole('button', { name: 'Retirar depreciação', hidden: true })),
  );
  expect(draft.value().scenarios[0]?.improvements).toEqual({ kind: 'case' });
});

it('calcula o evolutivo da revisão confirmada só quando pedido e exporta o laudo', async () => {
  let calls = 0;
  const client = createMemoryClient({
    overrides: {
      costEvolutive: async () => {
        calls += 1;
        return report;
      },
      exportCostEvolutiveDocx: async () => ({
        exported: true,
        path: 'C:/laudos/evolutivo.docx',
        sha256: '1'.repeat(64),
        sizeBytes: 10,
      }),
    },
  });
  const appraisal = {
    id: '00000000-0000-4000-8000-000000000005',
    revision: 5,
    document: { ...document, costEvolutive: newCostEvolutive(newExternalLand([], document.baseDate)) },
    documentHash: '0'.repeat(64),
    updatedAt: '2026-12-11T00:00:00Z',
  } as RuntimeAppraisal;
  render(
    <QueryClientProvider client={new QueryClient()}>
      <CostEvolutiveRead client={client} appraisal={appraisal} dirty />
    </QueryClientProvider>,
  );
  expect(calls).toBe(0);
  expect(screen.getByText(/alterações não confirmadas/)).toBeVisible();
  click('Calcular o evolutivo da revisão 5');
  expect(await screen.findByRole('region', { name: 'Análise do evolutivo' })).toBeVisible();
  expect(calls).toBe(1);
  click('Exportar o laudo do evolutivo (DOCX)');
  expect(await screen.findByText(/evolutivo\.docx/)).toBeVisible();
});

it('o cliente em memória não inventa evolutivo nem terreno sem núcleo', async () => {
  await expect(createMemoryClient().costEvolutive('x', 1)).rejects.toThrow(/indisponíve/);
  await expect(createMemoryClient().listLandDecisions()).rejects.toThrow(/indisponíve/);
});
