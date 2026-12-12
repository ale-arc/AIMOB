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

/** Devolve linhas retiradas à lista; a que teve o identificador reusado recebe outro. */
export function restoreRows<Row extends { id: string }>(
  prefix: string,
  rows: readonly Row[],
  retired: readonly Row[],
): Row[] {
  const restored = [...rows];
  for (const row of retired) {
    const taken = restored.some(item => item.id === row.id);
    restored.push(taken ? { ...row, id: nextId(prefix, restored) } : row);
  }
  return restored;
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

/** Só a despesa do proprietário que já abate a renda líquida admite recuperação. */
export const admitsRecovery = (expense: IncomeExpense): boolean =>
  expense.payer === 'owner' && expense.includedInNetIncome;

/** Recuperações retiradas por uma mudança na despesa, com a despesa como era antes dela. */
export type RetiredRecoveries = {
  expense: IncomeExpense;
  recoveries: readonly IncomeRecovery[];
};

export type Formation = IncomeCapitalization['income'];

/** Troca a despesa e retira as recuperações que ela deixa de admitir. */
export function changeExpense(
  income: Formation,
  next: IncomeExpense,
): { income: Formation; retired?: RetiredRecoveries } {
  const changed = {
    ...income,
    expenses: income.expenses.map(item => (item.id === next.id ? next : item)),
  };
  const expense = income.expenses.find(item => item.id === next.id);
  const recoveries = income.recoveries.filter(item => item.expenseId === next.id);
  if (!expense || admitsRecovery(next) || !recoveries.length) return { income: changed };
  return {
    income: {
      ...changed,
      recoveries: income.recoveries.filter(item => item.expenseId !== next.id),
    },
    retired: { expense, recoveries },
  };
}

/** Retiradas que ainda se podem desfazer: a despesa segue na lista e sem outra recuperação. */
export const pendingRetirements = (
  income: Formation,
  retirements: readonly RetiredRecoveries[],
): readonly RetiredRecoveries[] =>
  retirements.filter(
    ({ expense }) =>
      income.expenses.some(item => item.id === expense.id) &&
      !income.recoveries.some(item => item.expenseId === expense.id),
  );

/**
 * Desfaz a retirada: a despesa volta ao pagador e à dedução de antes, e as recuperações voltam à
 * lista. O que foi editado depois permanece, e uma recuperação cujo identificador foi reusado
 * recebe outro.
 */
export function restoreRecoveries(income: Formation, retired: RetiredRecoveries): Formation {
  const { id, payer, includedInNetIncome } = retired.expense;
  return {
    ...income,
    expenses: income.expenses.map(item =>
      item.id === id ? { ...item, payer, includedInNetIncome } : item,
    ),
    recoveries: restoreRows('recuperacao', income.recoveries, retired.recoveries),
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
