import type {
  IncomeDcf,
  IncomeDcfRefusal,
  IncomeExitExpense,
  IncomeResidual,
  IncomeSchedule,
} from '@aimob/contracts';
import { nextId } from './income-capitalization';
import { pendingSource } from './income-schedule';

export type ResidualKind = IncomeResidual['kind'];
type Regime = IncomeSchedule['monetaryBasis']['regime'];

export const residualKindLabels: Record<ResidualKind, string> = {
  sale: 'Venda no fim do horizonte',
  post_horizon_capitalization: 'Capitalização da renda posterior ao horizonte',
  none_justified: 'Sem residual, com justificativa',
};

/** Encerramento inicial de cada alternativa: tudo pendente, nada presumido. */
export function newResidual(kind: ResidualKind, regime: Regime): IncomeResidual {
  switch (kind) {
    case 'sale':
      return {
        kind,
        grossSalePrice: '0',
        saleSource: pendingSource('Preço de venda ainda sem fonte declarada.'),
        exitExpenses: [],
      };
    case 'post_horizon_capitalization':
      return {
        kind,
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

export function newIncomeDcf(regime: Regime): IncomeDcf {
  return { residual: newResidual('none_justified', regime) };
}

export function newExitExpense(expenses: readonly IncomeExitExpense[]): IncomeExitExpense {
  return {
    id: nextId('saida', expenses),
    amount: '0',
    source: pendingSource('Despesa de saída ainda sem fonte declarada.'),
  };
}

/** Taxa de saída sempre no regime dos valores do cronograma. */
export function withRegime(residual: IncomeResidual, regime: Regime): IncomeResidual {
  return residual.kind === 'post_horizon_capitalization'
    ? { ...residual, exitCapitalizationRate: { ...residual.exitCapitalizationRate, regime } }
    : residual;
}

export const dcfRefusalLabels: Record<IncomeDcfRefusal, string> = {
  contract_not_qualified: 'contrato, família e caso sem qualificação executável',
  pending_premises: 'há premissas sem fonte declarada',
  nonpositive_discount_rate: 'taxa de desconto zero ou negativa sem qualificação específica',
  stabilization_not_demonstrated: 'estabilização da renda posterior ao horizonte não demonstrada',
  nonpositive_value: 'valor zero ou negativo, mantido como diagnóstico',
};
