import type {
  IncomeCapitalization,
  IncomeExpense,
  IncomeRecovery,
  IncomeRefusal,
} from '@aimob/contracts';
import { pendingSource } from './income-schedule';

/** Premissas iniciais: tudo pendente, na data-base do caso, sem despesas declaradas. */
export function newIncomeCapitalization(baseDate: string): IncomeCapitalization {
  return {
    monetaryBasis: { currency: 'BRL', baseDate, regime: 'real' },
    income: {
      rentalBasis: 'market',
      grossMonthlyRent: '0',
      rentSource: pendingSource('Aluguel ainda sem fonte declarada.'),
      vacancyRate: '0',
      vacancySource: pendingSource('Vacância ainda sem fonte declarada.'),
      defaultRate: '0',
      defaultSource: pendingSource('Inadimplência ainda sem fonte declarada.'),
      expenses: [],
      recoveries: [],
    },
    stabilization: pendingSource('Condição estabilizada ainda não demonstrada.'),
    capitalizationRate: {
      value: '0.08',
      period: 'annual',
      regime: 'real',
      source: pendingSource('Taxa de capitalização a fundamentar.'),
    },
  };
}

/** Primeiro identificador `prefixo-n` ainda livre na lista. */
export function nextId(prefix: string, items: readonly { id: string }[]): string {
  const taken = new Set(items.map(item => item.id));
  let index = items.length + 1;
  while (taken.has(`${prefix}-${index}`)) index += 1;
  return `${prefix}-${index}`;
}

export function newExpense(expenses: readonly IncomeExpense[]): IncomeExpense {
  return {
    id: nextId('despesa', expenses),
    kind: 'owner_expense',
    amount: '0',
    payer: 'owner',
    includedInNetIncome: true,
    source: pendingSource('Despesa ainda sem fonte declarada.'),
  };
}

export function newRecovery(
  recoveries: readonly IncomeRecovery[],
  expenseId: string,
): IncomeRecovery {
  return {
    id: nextId('recuperacao', recoveries),
    expenseId,
    amount: '0',
    source: pendingSource('Recuperação ainda sem fonte declarada.'),
  };
}

export const expenseKindLabels = {
  owner_expense: 'Despesa do proprietário',
  operation_tax: 'Tributo da operação',
  reinvestment: 'Reinvestimento',
} as const;

export const payerLabels = { owner: 'Proprietário', tenant: 'Ocupante' } as const;

export const refusalLabels: Record<IncomeRefusal, string> = {
  contract_not_qualified: 'contrato, família e caso sem qualificação executável',
  stabilization_not_demonstrated: 'estabilização da renda não demonstrada',
  pending_premises: 'há premissas sem fonte declarada',
  nonpositive_value: 'valor zero ou negativo, mantido como diagnóstico',
};
