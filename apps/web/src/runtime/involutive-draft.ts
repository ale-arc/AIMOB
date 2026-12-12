/** Coerência do rascunho do involutivo: retiradas em cascata, com desfazer, e saldos imediatos. */
import {
  exactDecimalPattern,
  type Involutive,
  type InvolutiveBudget,
  type InvolutiveCharge,
  type InvolutivePayment,
  type InvolutiveProduct,
  type InvolutiveSale,
} from '@aimob/contracts';
import { sumDecimals } from './decimal';
import { restoreRows } from './income-capitalization';

/** Um produto, um orçamento ou as linhas fora do horizonte, com tudo o que saiu junto. */
export type InvolutiveRetirement = {
  cause: 'product' | 'budget' | 'horizon';
  products: readonly InvolutiveProduct[];
  budgets: readonly InvolutiveBudget[];
  sales: readonly InvolutiveSale[];
  payments: readonly InvolutivePayment[];
  acquisitionCharges: readonly InvolutiveCharge[];
  /** Produtos que estavam marcados como estoque mantido. */
  retainedProductIds: readonly string[];
};

const nothing = {
  products: [],
  budgets: [],
  sales: [],
  payments: [],
  acquisitionCharges: [],
  retainedProductIds: [],
};

const retainedIn = ({ residual }: Involutive): readonly string[] =>
  residual.kind === 'post_horizon_capitalization' ? residual.retainedProductIds : [];

/** O produto, suas vendas e sua marca de estoque mantido. */
export const productRetirement = (
  value: Involutive,
  product: InvolutiveProduct,
): InvolutiveRetirement => ({
  ...nothing,
  cause: 'product',
  products: [product],
  sales: value.sales.filter(sale => sale.productId === product.id),
  retainedProductIds: retainedIn(value).filter(id => id === product.id),
});

/** O orçamento e seus desembolsos. */
export const budgetRetirement = (
  value: Involutive,
  budget: InvolutiveBudget,
): InvolutiveRetirement => ({
  ...nothing,
  cause: 'budget',
  budgets: [budget],
  payments: value.payments.filter(payment => payment.budgetId === budget.id),
});

export const outsideHorizon = (month: number, horizon: number) => month < 0 || month > horizon;

/** Vendas, desembolsos e encargos fora de 0..H. */
export function horizonRetirement(value: Involutive): InvolutiveRetirement {
  const outside = (row: { month: number }) => outsideHorizon(row.month, value.horizonMonths);
  return {
    ...nothing,
    cause: 'horizon',
    sales: value.sales.filter(outside),
    payments: value.payments.filter(outside),
    acquisitionCharges: value.acquisitionCharges.filter(outside),
  };
}

/** O que saiu além do próprio item, nomeado para o aviso. */
export const linkedItems = (retired: InvolutiveRetirement): readonly string[] => [
  ...retired.sales.map(sale => `venda ${sale.id}`),
  ...retired.payments.map(payment => `desembolso ${payment.id}`),
  ...retired.acquisitionCharges.map(charge => `encargo ${charge.id}`),
  ...retired.retainedProductIds.map(id => `marca de estoque mantido de ${id}`),
];

function without<Row>(rows: readonly Row[], retired: readonly Row[]): Row[] {
  const gone = new Set(retired);
  return rows.filter(row => !gone.has(row));
}

const withRetained = (value: Involutive, retainedProductIds: string[]): Involutive =>
  value.residual.kind === 'post_horizon_capitalization'
    ? { ...value, residual: { ...value.residual, retainedProductIds } }
    : value;

export function retire(value: Involutive, retired: InvolutiveRetirement): Involutive {
  const { project } = value;
  return withRetained(
    {
      ...value,
      project: {
        ...project,
        products: without(project.products, retired.products),
        budgets: without(project.budgets, retired.budgets),
      },
      sales: without(value.sales, retired.sales),
      payments: without(value.payments, retired.payments),
      acquisitionCharges: without(value.acquisitionCharges, retired.acquisitionCharges),
    },
    without(retainedIn(value), retired.retainedProductIds),
  );
}

/** Desfaz a retirada no fim de cada lista; o que foi editado depois permanece. */
export function restore(value: Involutive, retired: InvolutiveRetirement): Involutive {
  const { project } = value;
  return withRetained(
    {
      ...value,
      project: {
        ...project,
        products: [...project.products, ...retired.products],
        budgets: [...project.budgets, ...retired.budgets],
      },
      sales: restoreRows('venda', value.sales, retired.sales),
      payments: restoreRows('desembolso', value.payments, retired.payments),
      acquisitionCharges: restoreRows(
        'encargo',
        value.acquisitionCharges,
        retired.acquisitionCharges,
      ),
    },
    [...retainedIn(value), ...retired.retainedProductIds],
  );
}

/**
 * Retiradas que ainda se podem desfazer: nenhum outro item tomou o identificador do que saiu, e
 * cada linha que voltaria encontra o seu produto ou orçamento.
 */
export function pendingRetirements(
  { project }: Involutive,
  retirements: readonly InvolutiveRetirement[],
): readonly InvolutiveRetirement[] {
  const products = new Set(project.products.map(item => item.id));
  const budgets = new Set(project.budgets.map(item => item.id));
  return retirements.filter(retired => {
    const own = new Set([...retired.products, ...retired.budgets].map(item => item.id));
    return (
      !retired.products.some(item => products.has(item.id)) &&
      !retired.budgets.some(item => budgets.has(item.id)) &&
      retired.sales.every(sale => own.has(sale.productId) || products.has(sale.productId)) &&
      retired.payments.every(payment => own.has(payment.budgetId) || budgets.has(payment.budgetId))
    );
  });
}

/** Declarado contra o acumulado das linhas; `remaining` negativo é excesso. */
export type Balance = { used: string; declared: string; remaining: string };

/** Saldo exato do rascunho; sem valor quando alguma parcela não é um decimal legível. */
export function balanceOf(declared: string, parts: readonly string[]): Balance | undefined {
  if (![declared, ...parts].every(value => exactDecimalPattern.test(value))) return undefined;
  const used = sumDecimals(parts);
  const negated = used.startsWith('-') ? used.slice(1) : `-${used}`;
  return { used, declared, remaining: sumDecimals([declared, negated]) };
}
