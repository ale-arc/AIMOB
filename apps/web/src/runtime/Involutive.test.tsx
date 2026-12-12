import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { fireEvent, render, screen, within } from '@testing-library/react';
import { Schema } from 'effect';
import { useState } from 'react';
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
import {
  newBudget,
  newCharge,
  newInvolutive,
  newInvolutiveResidual,
  newPayment,
  newProduct,
  newSale,
} from './involutive-premises';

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
  const exitRate = within(screen.getByRole('group', { name: 'Taxa de capitalização de saída' }));
  expect(exitRate.queryByRole('option', { name: 'Mensal' })).toBeNull();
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

/** Dois produtos e dois orçamentos com vínculos, como o rascunho os mantém. */
function renderLinked() {
  const document = newDocument(true);
  const empty = newInvolutive(document.baseDate);
  const [first] = empty.project.products;
  const [budget] = empty.project.budgets;
  const sale = newSale([], 'produto-2');
  const payment = { ...newPayment([], 'orcamento-1'), amount: '100.5' };
  const initial: Involutive = {
    ...empty,
    project: {
      ...empty.project,
      products: [{ ...first!, totalQuantity: '3' }, newProduct([first!])],
      budgets: [{ ...budget!, amount: '100.5' }, newBudget([budget!])],
    },
    sales: [
      sale,
      { ...newSale([sale], 'produto-1'), month: 8, quantity: '2' },
    ],
    payments: [
      payment,
      { ...newPayment([payment], 'orcamento-2'), month: 12 },
    ],
    residual: newInvolutiveResidual('post_horizon_capitalization', 'real', ['produto-1']),
    acquisitionCharges: [{ ...newCharge([]), month: 10 }],
  };
  let current: Involutive | undefined = initial;
  function Draft() {
    const [value, setValue] = useState<Involutive | undefined>(initial);
    current = value;
    return (
      <>
        <InvolutiveEditor
          value={value}
          document={document}
          disabled={false}
          onChange={setValue}
          onRemove={() => setValue(undefined)}
        />
        <button type="button" onClick={() => setValue({ ...initial })}>
          Trocar o rascunho por fora
        </button>
      </>
    );
  }
  render(<Draft />);
  return { initial, value: () => current! };
}

const ids = (rows: readonly { id: string }[]) => rows.map(row => row.id);
const retained = ({ residual }: Involutive) =>
  residual.kind === 'post_horizon_capitalization' ? residual.retainedProductIds : undefined;
const click = (name: string) => fireEvent.click(screen.getByRole('button', { name }));
const undo = (what: string) =>
  screen.queryByRole('button', { name: `Desfazer a retirada ${what}` });
const setHorizon = (months: string) =>
  fireEvent.change(screen.getByRole('spinbutton', { name: 'Horizonte em meses' }), {
    target: { value: months },
  });
const inGroup = (name: string) => within(screen.getByRole('group', { name }));

it('retirar o produto leva vendas e estoque mantido com aviso, e desfazer restaura', () => {
  const { initial, value } = renderLinked();
  expect(screen.queryByRole('status')).toBeNull();
  click('Retirar produto produto-1');
  expect(ids(value().project.products)).toEqual(['produto-2']);
  expect(ids(value().sales)).toEqual(['venda-1']);
  expect(retained(value())).toEqual([]);
  expect(screen.getByRole('status')).toHaveTextContent(
    'Retirado o produto produto-1, com venda venda-2, marca de estoque mantido de produto-1.',
  );

  // O que mudou depois da retirada permanece, e a venda de identificador reusado recebe outro.
  click('Acrescentar venda');
  click('Desfazer a retirada do produto produto-1');
  expect(value().project.products).toEqual([...initial.project.products].reverse());
  expect(value().sales.map(sale => [sale.id, sale.productId, sale.quantity])).toEqual([
    ['venda-1', 'produto-2', '1'],
    ['venda-2', 'produto-2', '1'],
    ['venda-3', 'produto-1', '2'],
  ]);
  expect(retained(value())).toEqual(['produto-1']);
  expect(undo('do produto produto-1')).toBeNull();
});

it('retirar o orçamento leva os desembolsos com aviso, e desfazer restaura', () => {
  const { initial, value } = renderLinked();
  click('Retirar orçamento orcamento-2');
  expect(ids(value().project.budgets)).toEqual(['orcamento-1']);
  expect(ids(value().payments)).toEqual(['desembolso-1']);
  expect(screen.getByRole('status')).toHaveTextContent(
    'Retirado o orçamento orcamento-2, com desembolso desembolso-2.',
  );
  click('Desfazer a retirada do orçamento orcamento-2');
  expect(value()).toEqual(initial);
  expect(screen.queryByRole('status')).toBeNull();
});

it('reduzir o horizonte destaca as linhas de fora, que saem a pedido e podem voltar', () => {
  const { initial, value } = renderLinked();
  setHorizon('8');
  expect(value().payments).toEqual(initial.payments);
  expect(screen.getByRole('status')).toHaveTextContent(
    'Fora do horizonte de 0 a 8: desembolso desembolso-2, encargo encargo-1.',
  );
  const month = inGroup('Desembolso desembolso-2').getByRole('spinbutton', { name: /^Mês/ });
  expect(month).toHaveAttribute('aria-invalid', 'true');

  click('Retirar as linhas fora do horizonte');
  expect(ids(value().payments)).toEqual(['desembolso-1']);
  expect(value().acquisitionCharges).toEqual([]);
  expect(ids(value().sales)).toEqual(['venda-1', 'venda-2']);
  expect(screen.getByRole('status')).toHaveTextContent('Linhas fora do horizonte retiradas');
  setHorizon('12');
  click('Desfazer a retirada das linhas fora do horizonte');
  expect(value()).toEqual(initial);
});

it('a retirada que depende de outra espera por ela, sem se prender a um item novo', () => {
  const { initial, value } = renderLinked();
  setHorizon('8');
  click('Retirar as linhas fora do horizonte');
  click('Retirar orçamento orcamento-2');
  expect(undo('das linhas fora do horizonte')).toBeNull();
  click('Acrescentar orçamento');
  expect(ids(value().project.budgets)).toEqual(['orcamento-1', 'orcamento-3']);
  expect(undo('das linhas fora do horizonte')).toBeNull();

  click('Desfazer a retirada do orçamento orcamento-2');
  click('Desfazer a retirada das linhas fora do horizonte');
  expect(ids(value().project.budgets)).toEqual(['orcamento-1', 'orcamento-3', 'orcamento-2']);
  expect(value().payments).toEqual(initial.payments);
  expect(value().acquisitionCharges).toEqual(initial.acquisitionCharges);
});

it('o rascunho trocado por fora encerra o aviso e o desfazer', () => {
  renderLinked();
  click('Retirar produto produto-1');
  expect(undo('do produto produto-1')).not.toBeNull();
  click('Trocar o rascunho por fora');
  expect(undo('do produto produto-1')).toBeNull();
});

it('mostra o saldo exato do orçamento e do estoque e destaca a divergência', () => {
  renderLinked();
  const product = inGroup('Produto produto-1');
  const budget = inGroup('Orçamento orcamento-1');
  expect(product.getByText(/Vendas contra o estoque/)).toHaveTextContent('2 vendidos de 3; restam 1.');
  expect(budget.getByText(/Desembolsos contra/)).toHaveTextContent(
    '100,5 desembolsados de 100,5; sem saldo.',
  );
  expect(screen.queryByRole('status')).toBeNull();

  const quantity = inGroup('Venda venda-2').getByRole('textbox', { name: 'Quantidade' });
  fireEvent.change(quantity, { target: { value: '4' } });
  expect(product.getByRole('status')).toHaveTextContent('Divergência. ');
  expect(product.getByRole('status')).toHaveTextContent('4 vendidos de 3; excede em 1.');

  const amount = inGroup('Desembolso desembolso-1').getByRole('textbox', { name: 'Valor' });
  fireEvent.change(amount, { target: { value: '100.25' } });
  expect(budget.getByRole('status')).toHaveTextContent('faltam 0,25.');
  fireEvent.change(amount, { target: { value: '100.5x' } });
  expect(budget.queryByRole('status')).toBeNull();
  expect(budget.getByText(/indisponível, há valor fora do formato/)).toBeVisible();
});
