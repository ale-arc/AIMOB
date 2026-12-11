import type {
  Involutive,
  InvolutiveBudget,
  InvolutiveCharge,
  InvolutivePayment,
  InvolutiveProduct,
  InvolutiveResidual,
  InvolutiveSale,
} from '@aimob/contracts';
import { nextId } from './income-capitalization';
import { pendingSource } from './income-schedule';

type Regime = Involutive['monetaryBasis']['regime'];
export type InvolutiveResidualKind = InvolutiveResidual['kind'];

export const unitLabels: Record<InvolutiveProduct['unit'], string> = {
  un: 'Unidades',
  m2: 'Metros quadrados',
};

/** Terreno, financiamento e lucro do empreendedor não são orçamentos do projeto. */
export const budgetKindLabels: Record<InvolutiveBudget['kind'], string> = {
  construction: 'Construção',
  infrastructure: 'Infraestrutura',
  marketing: 'Comercialização',
  operation_tax: 'Tributos da operação',
  reinvestment: 'Reinvestimento',
};

export const involutiveResidualLabels: Record<InvolutiveResidualKind, string> = {
  remaining_stock_sale: 'Venda do estoque remanescente no fim do horizonte',
  post_horizon_capitalization: 'Capitalização da renda do estoque mantido',
  none_justified: 'Sem residual, com justificativa',
};

export function newProduct(products: readonly InvolutiveProduct[]): InvolutiveProduct {
  return {
    id: nextId('produto', products),
    designation: 'Produto',
    unit: 'un',
    totalQuantity: '1',
    unitPrice: '0',
    source: pendingSource('Preço e estoque ainda sem fonte declarada.'),
  };
}

export function newBudget(budgets: readonly InvolutiveBudget[]): InvolutiveBudget {
  const id = nextId('orcamento', budgets);
  return {
    id,
    kind: 'construction',
    description: 'Orçamento do projeto',
    scopeKeys: [id],
    amount: '0',
    source: pendingSource('Orçamento ainda sem fonte declarada.'),
  };
}

export function newSale(sales: readonly InvolutiveSale[], productId: string): InvolutiveSale {
  return {
    id: nextId('venda', sales),
    month: 1,
    productId,
    quantity: '1',
    source: pendingSource('Absorção ainda sem fonte declarada.'),
  };
}

export function newPayment(payments: readonly InvolutivePayment[], budgetId: string): InvolutivePayment {
  return {
    id: nextId('desembolso', payments),
    month: 0,
    budgetId,
    amount: '0',
    source: pendingSource('Desembolso ainda sem fonte declarada.'),
  };
}

export function newCharge(charges: readonly InvolutiveCharge[]): InvolutiveCharge {
  return {
    id: nextId('encargo', charges),
    month: 0,
    coefficient: '0',
    source: pendingSource('Encargo de aquisição ainda sem fonte declarada.'),
  };
}

/** Encerramento inicial de cada alternativa: tudo pendente, nada presumido. */
export function newInvolutiveResidual(
  kind: InvolutiveResidualKind,
  regime: Regime,
  retainedProductIds: string[] = [],
): InvolutiveResidual {
  switch (kind) {
    case 'remaining_stock_sale':
      return {
        kind,
        exitExpenses: [],
        source: pendingSource('Venda do estoque remanescente ainda sem fonte declarada.'),
      };
    case 'post_horizon_capitalization':
      return {
        kind,
        retainedProductIds,
        monthlyNetIncome: Array.from({ length: 12 }, () => '0'),
        incomeSource: pendingSource('Renda posterior ao horizonte ainda sem fonte declarada.'),
        stabilization: pendingSource('Condição estabilizada ainda não demonstrada.'),
        exitCapitalizationRate: {
          value: '0.08',
          period: 'annual',
          regime,
          source: pendingSource('Taxa de capitalização de saída a fundamentar.'),
        },
      };
    case 'none_justified':
      return { kind, justification: pendingSource('Justifique a ausência de residual.') };
  }
}

/** Involutivo inicial: um produto, um orçamento, um desembolso, nenhum encargo. */
export function newInvolutive(baseDate: string): Involutive {
  const product = newProduct([]);
  const budget = newBudget([]);
  return {
    monetaryBasis: { currency: 'BRL', baseDate, regime: 'real' },
    horizonMonths: 12,
    discountRate: {
      value: '0.01',
      period: 'monthly',
      regime: 'real',
      source: pendingSource('Taxa de desconto, com a remuneração do empreendedor, a fundamentar.'),
    },
    project: {
      declaration: 'Aproveitamento hipotético a descrever.',
      source: pendingSource('Projeto ainda sem fonte declarada.'),
      products: [product],
      budgets: [budget],
    },
    sales: [],
    payments: [newPayment([], budget.id)],
    residual: newInvolutiveResidual('none_justified', 'real'),
    acquisitionCharges: [],
  };
}

/** Taxas sempre no regime dos valores e data-base sempre a do caso. */
export function aligned(value: Involutive, baseDate: string): Involutive {
  const regime = value.monetaryBasis.regime;
  const residual = value.residual;
  return {
    ...value,
    monetaryBasis: { ...value.monetaryBasis, baseDate },
    discountRate: { ...value.discountRate, regime },
    residual:
      residual.kind === 'post_horizon_capitalization'
        ? { ...residual, exitCapitalizationRate: { ...residual.exitCapitalizationRate, regime } }
        : residual,
  };
}
