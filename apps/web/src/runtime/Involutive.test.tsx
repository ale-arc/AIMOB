import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { fireEvent, render, screen, within } from '@testing-library/react';
import { Schema } from 'effect';
import {
  involutiveSchema,
  involutiveValuationSchema,
  type Involutive,
  type RuntimeAppraisal,
  type RuntimeDocument,
} from '@aimob/contracts';
import { expect, it } from '#test';
import fixtures from '../../../../protocols/ipc/0.1.0/wire-fixtures.json';
import { createMemoryClient } from '../client';
import { newDocument } from './document';
import { InvolutiveEditor, InvolutiveRead, InvolutiveView } from './Involutive';
import { newInvolutive } from './involutive-premises';

const valuation = Schema.decodeUnknownSync(involutiveValuationSchema)(
  fixtures.responses.involutive,
);

it('mostra fluxos, estoque, equação de aquisição, valor do terreno e recusas do núcleo', () => {
  render(<InvolutiveView valuation={valuation} />);
  const flows = within(screen.getByRole('table', { name: 'Fluxos do desenvolvimento' }));
  expect(flows.getByRole('row', { name: /^Data-base/ })).toHaveTextContent('-200.000,00');
  expect(flows.getByRole('row', { name: /^Residual/ })).toHaveTextContent('615.000,00');
  const stock = within(screen.getByRole('table', { name: 'Estoque no fim do horizonte' }));
  expect(stock.getByRole('row', { name: /^loja/ })).toHaveTextContent('60,25');
  expect(screen.getByRole('table', { name: 'Encargos de aquisição' })).toBeVisible();
  expect(screen.getByText(/Desenvolvimento sem terreno/)).toHaveTextContent('1.183.623,81');
  expect(screen.getByText(/Valor do terreno/)).toHaveTextContent('1.138.208,18');
  expect(screen.getByText(/Valor do terreno/)).toHaveTextContent('45.415,63');
  const refusals = within(screen.getByRole('list', { name: 'Recusas de adoção do involutivo' }));
  expect(refusals.getByText(/estabilização da renda posterior/)).toBeVisible();
});

function editor(document: RuntimeDocument) {
  let value: Involutive | undefined;
  const element = () => (
    <InvolutiveEditor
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

it('declara o projeto sem campo de terreno, financiamento ou lucro, na data-base do caso', () => {
  const document = { ...newDocument(true), baseDate: '2026-11-21' } as RuntimeDocument;
  const state = editor(document);
  fireEvent.click(screen.getByRole('button', { name: 'Declarar método involutivo' }));
  expect(state.value()).toEqual(newInvolutive('2026-11-21'));
  expect(() => Schema.decodeUnknownSync(involutiveSchema)(state.value())).not.toThrow();
  state.rerender();

  const kinds = screen.getByRole('combobox', { name: 'Categoria' });
  const options = within(kinds)
    .getAllByRole('option')
    .map(option => option.getAttribute('value'));
  expect(options).not.toContain('land_purchase');
  expect(options).not.toContain('entrepreneur_profit');

  fireEvent.change(screen.getByRole('combobox', { name: 'Base dos valores' }), {
    target: { value: 'nominal' },
  });
  expect(state.value()?.discountRate.regime).toBe('nominal');
  state.rerender();

  fireEvent.click(screen.getByRole('button', { name: 'Acrescentar venda' }));
  state.rerender();
  fireEvent.click(screen.getByRole('button', { name: 'Acrescentar encargo' }));
  state.rerender();
  expect(state.value()?.sales.map(sale => sale.productId)).toEqual(['produto-1']);
  expect(state.value()?.acquisitionCharges.map(charge => charge.id)).toEqual(['encargo-1']);

  fireEvent.change(screen.getByRole('combobox', { name: 'Encerramento do horizonte' }), {
    target: { value: 'post_horizon_capitalization' },
  });
  state.rerender();
  fireEvent.click(screen.getByRole('checkbox', { name: 'Produto' }));
  const residual = state.value()?.residual;
  if (residual?.kind !== 'post_horizon_capitalization') throw new Error('kind');
  expect(residual.retainedProductIds).toEqual(['produto-1']);
  expect(residual.exitCapitalizationRate.regime).toBe('nominal');
  expect(() => Schema.decodeUnknownSync(involutiveSchema)(state.value())).not.toThrow();
});

it('resolve o terreno da revisão confirmada só quando pedido', async () => {
  let calls = 0;
  const client = createMemoryClient({
    overrides: {
      involutive: async () => {
        calls += 1;
        return valuation;
      },
    },
  });
  const appraisal = {
    id: '00000000-0000-4000-8000-000000000003',
    revision: 3,
    document: { ...newDocument(true), involutive: newInvolutive('2026-11-21') },
    documentHash: '0'.repeat(64),
    updatedAt: '2026-12-11T00:00:00Z',
  } as RuntimeAppraisal;
  render(
    <QueryClientProvider client={new QueryClient()}>
      <InvolutiveRead client={client} appraisal={appraisal} dirty={false} />
    </QueryClientProvider>,
  );
  expect(calls).toBe(0);
  fireEvent.click(screen.getByRole('button', { name: 'Resolver o terreno da revisão 3' }));
  expect(await screen.findByRole('region', { name: 'Método involutivo' })).toBeVisible();
  expect(calls).toBe(1);
});

it('o cliente em memória não inventa terreno sem núcleo', async () => {
  await expect(createMemoryClient().involutive('x', 1)).rejects.toThrow(/indisponível/);
});
