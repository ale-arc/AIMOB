import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { fireEvent, render, screen, within } from '@testing-library/react';
import { Schema } from 'effect';
import {
  costCompositionSchema,
  costImportPreviewSchema,
  costReproductionSchema,
  type CostComposition,
  type CostImportRequest,
  type RuntimeAppraisal,
} from '@aimob/contracts';
import { expect, it } from '#test';
import fixtures from '../../../../protocols/ipc/0.1.0/wire-fixtures.json';
import { createMemoryClient } from '../client';
import { newDocument } from './document';
import {
  CostCompositionEditor,
  CostReproductionRead,
  CostReproductionView,
} from './CostComposition';
import { newCostComposition } from './cost-composition';

const reproduction = Schema.decodeUnknownSync(costReproductionSchema)(
  fixtures.responses.costReproduction,
);
const importPreview = Schema.decodeUnknownSync(costImportPreviewSchema)(
  fixtures.responses.costImportPreview,
);

it('mostra a reprodução, o custo unitário e todas as recusas do núcleo', () => {
  render(<CostReproductionView reproduction={reproduction} />);
  const table = screen.getByRole('table', { name: /sem terreno/ });
  expect(table).toHaveTextContent('226.800,00');
  expect(table).toHaveTextContent('C = 2.268,00/m²');
  const refusals = within(screen.getByRole('list', { name: 'Recusas de adoção' }));
  expect(refusals.getByText(/fontes de custo do caso sem qualificação/)).toBeVisible();
  expect(refusals.getByText(/não é custo de reedição/)).toBeVisible();
  expect(screen.getByText(/Premissas pendentes: source:cub-rs:chargeRegime/)).toBeVisible();
});

function editor(client = createMemoryClient()) {
  const document = newDocument(true);
  let value: CostComposition | undefined;
  const element = () => (
    <CostCompositionEditor
      value={value}
      document={document}
      client={client}
      disabled={false}
      onChange={next => (value = next)}
      onRemove={() => (value = undefined)}
    />
  );
  const view = render(element());
  return { document, value: () => value, rerender: () => view.rerender(element()) };
}

it('declara fontes e benfeitorias por orçamento e por CUB, sem terreno', () => {
  const draft = editor();
  fireEvent.click(screen.getByRole('button', { name: 'Declarar fontes e composição do custo' }));
  expect(draft.value()).toEqual(newCostComposition(draft.document.baseDate));
  draft.rerender();
  fireEvent.click(screen.getByRole('button', { name: 'Acrescentar fonte CUB' }));
  draft.rerender();
  fireEvent.click(screen.getByRole('button', { name: 'Acrescentar benfeitoria por CUB' }));
  draft.rerender();
  fireEvent.click(screen.getByRole('button', { name: 'Acrescentar benfeitoria por orçamento' }));
  draft.rerender();
  const value = draft.value()!;
  expect(value.sources.map(source => source.data.kind)).toEqual(['cub']);
  expect(value.components.map(component => component.method)).toEqual(['cub', 'budget']);
  const cub = value.components[0]!;
  expect(cub.method === 'cub' && cub.sourceId).toBe('cub-1');
  expect(cub.coverage.map(item => item.treatment)).toEqual(Array(7).fill('pending'));
  expect(() => Schema.decodeUnknownSync(costCompositionSchema)(value)).not.toThrow();
  expect(JSON.stringify(value)).not.toMatch(/land|terreno/i);

  const component = screen.getByRole('group', { name: 'Componente benfeitoria-1' });
  const ofd = within(component).getByRole('group', { name: /Dedução OFd/ });
  fireEvent.change(within(ofd).getByRole('combobox', { name: 'Situação' }), {
    target: { value: 'not_applicable' },
  });
  const updated = draft.value()!.components[0]!;
  expect(updated.method === 'cub' && updated.additions.OFd).toEqual({
    state: 'not_applicable',
    coverageKey: 'direct_foundations',
    statement: 'Parcela a declarar.',
  });
});

it('linha de serviço sem linha de preço escolhida diz o que falta em vez de "—"', () => {
  const draft = editor();
  fireEvent.click(screen.getByRole('button', { name: 'Declarar fontes e composição do custo' }));
  draft.rerender();
  fireEvent.click(screen.getByRole('button', { name: 'Acrescentar benfeitoria por orçamento' }));
  draft.rerender();
  fireEvent.click(screen.getByRole('button', { name: 'Acrescentar serviço' }));
  draft.rerender();
  const line = screen.getByRole('group', { name: /^Linha / });
  expect(line).toHaveTextContent('Serviço e unidade pendentes: escolha a linha de preço.');
  expect(line).not.toHaveTextContent('—');
});

it('confere a prévia da planilha antes de aplicar as linhas à fonte', async () => {
  const requests: CostImportRequest[] = [];
  const client = createMemoryClient({
    overrides: {
      readWorkbook: async () => ({
        sheets: [
          {
            name: 'Tabela',
            rows: [
              ['Código', 'Serviço', 'Descrição', 'Unid', 'Custo'],
              ['87503', 'alvenaria', 'Alvenaria', 'm2', '85,50'],
            ],
          },
        ],
      }),
      previewCostSourceImport: async request => {
        requests.push(request);
        return importPreview;
      },
    },
  });
  const draft = editor(client);
  fireEvent.click(screen.getByRole('button', { name: 'Declarar fontes e composição do custo' }));
  draft.rerender();
  fireEvent.click(screen.getByRole('button', { name: 'Acrescentar fonte de orçamento' }));
  draft.rerender();
  fireEvent.click(screen.getByText('Importar linhas de planilha (XLSX ou .xls)'));
  const file = new File([new Uint8Array([1, 2, 3])], 'tabela.xlsx');
  fireEvent.change(screen.getByLabelText('Arquivo da publicação'), { target: { files: [file] } });
  expect(await screen.findByText(/Arquivo tabela.xlsx/)).toBeVisible();
  for (const [label, column] of [
    ['Coluna de identificador da linha', 'Código'],
    ['Coluna de serviço', 'Serviço'],
    ['Coluna de descrição', 'Descrição'],
    ['Coluna de unidade', 'Unid'],
    ['Coluna de custo unitário', 'Custo'],
  ] as const) {
    fireEvent.change(screen.getByRole('combobox', { name: label }), { target: { value: column } });
  }
  fireEvent.click(screen.getByRole('button', { name: 'Conferir prévia' }));
  const preview = await screen.findByRole('region', { name: 'Prévia da importação' });
  expect(requests[0]?.mapping).toEqual({
    id: 'Código',
    serviceKey: 'Serviço',
    description: 'Descrição',
    unit: 'Unid',
    unitCost: 'Custo',
  });
  expect(requests[0]?.locale).toBe('pt_br');
  expect(preview).toHaveTextContent('preços pendentes 1');
  const apply = within(preview).getByRole('button', { name: /Aplicar 2 linha/ });
  expect(apply).toBeDisabled();
  expect(draft.value()!.sources[0]!.import).toBeUndefined();
  fireEvent.change(screen.getByLabelText('Justificativa da importação'), {
    target: { value: 'Tabela de referência da competência.' },
  });
  fireEvent.click(apply);
  const source = draft.value()!.sources[0]!;
  expect(source.data).toEqual(importPreview.data);
  expect(source.import?.fileName).toBe('tabela.xlsx');
  expect(source.import?.sha256).toMatch(/^[a-f0-9]{64}$/);
});

it('compõe a reprodução da revisão confirmada só quando pedido', async () => {
  let calls = 0;
  const client = createMemoryClient({
    overrides: {
      costReproduction: async () => {
        calls += 1;
        return reproduction;
      },
    },
  });
  const document = { ...newDocument(true), costComposition: newCostComposition('2026-11-21') };
  const appraisal = {
    id: '00000000-0000-4000-8000-000000000003',
    revision: 3,
    document,
    documentHash: '0'.repeat(64),
    updatedAt: '2026-12-11T00:00:00Z',
  } as RuntimeAppraisal;
  render(
    <QueryClientProvider client={new QueryClient()}>
      <CostReproductionRead client={client} appraisal={appraisal} dirty={false} />
    </QueryClientProvider>,
  );
  expect(calls).toBe(0);
  fireEvent.click(screen.getByRole('button', { name: 'Compor a reprodução da revisão 3' }));
  expect(await screen.findByRole('region', { name: 'Reprodução do custo' })).toBeVisible();
  expect(calls).toBe(1);
});

it('o cliente em memória não inventa custo sem núcleo', async () => {
  await expect(createMemoryClient().costReproduction('x', 1)).rejects.toThrow(/indisponível/);
  await expect(
    createMemoryClient().previewCostSourceImport({ kind: 'budget', locale: 'pt_br', rows: [], mapping: {} }),
  ).rejects.toThrow(/indisponível/);
});
