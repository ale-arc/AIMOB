import { Schema } from 'effect';
import {
  capitalizationRateSchema,
  exactDecimalPattern,
  incomeRatePeriodSchema,
  incomeRegimeSchema,
  incomeSourceSchema,
  monetaryBasisSchema,
} from './income-schedule.js';

/**
 * Capitalização direta da renda estabilizada (R2, `urban-income-capitalization@1.0.0`). Valores e
 * taxas atravessam o fio como decimais exatos em texto; nunca como número de ponto flutuante.
 */
const exactDecimal = Schema.String.check(Schema.isPattern(exactDecimalPattern));
const sha256 = Schema.String.check(Schema.isPattern(/^[a-f0-9]{64}$/));

export const rentalBasisSchema = Schema.Literals(['market', 'contract']);
export const incomeExpenseKindSchema = Schema.Literals([
  'owner_expense',
  'operation_tax',
  'reinvestment',
]);
export const incomePayerSchema = Schema.Literals(['owner', 'tenant']);

export const incomeExpenseSchema = Schema.Struct({
  id: Schema.String,
  kind: incomeExpenseKindSchema,
  amount: exactDecimal,
  payer: incomePayerSchema,
  includedInNetIncome: Schema.Boolean,
  source: incomeSourceSchema,
});
export const incomeRecoverySchema = Schema.Struct({
  id: Schema.String,
  expenseId: Schema.String,
  amount: exactDecimal,
  source: incomeSourceSchema,
});
export const incomeFormationSchema = Schema.Struct({
  rentalBasis: rentalBasisSchema,
  grossMonthlyRent: exactDecimal,
  rentSource: incomeSourceSchema,
  vacancyRate: exactDecimal,
  vacancySource: incomeSourceSchema,
  defaultRate: exactDecimal,
  defaultSource: incomeSourceSchema,
  expenses: Schema.Array(incomeExpenseSchema).pipe(Schema.mutable),
  recoveries: Schema.Array(incomeRecoverySchema).pipe(Schema.mutable),
});
export const incomeCapitalizationSchema = Schema.Struct({
  monetaryBasis: monetaryBasisSchema,
  income: incomeFormationSchema,
  stabilization: incomeSourceSchema,
  capitalizationRate: capitalizationRateSchema,
});

const contractSchema = Schema.Struct({ version: Schema.String, sha256 });
const amountSchema = Schema.Struct({ exact: exactDecimal, display2: exactDecimal });
export const incomeRefusalSchema = Schema.Literals([
  'contract_not_qualified',
  'stabilization_not_demonstrated',
  'pending_premises',
  'nonpositive_value',
]);

/** Taxa como declarada, sem conversão; comum à capitalização direta e à de saída (R3). */
export const declaredRateSchema = Schema.Struct({
  value: exactDecimal,
  period: incomeRatePeriodSchema,
  regime: incomeRegimeSchema,
});
/** Renda capitalizada por `ratio::divide`, com numerador e denominador originais. */
export const capitalizedValueSchema = Schema.Struct({
  amount: exactDecimal,
  display2: exactDecimal,
  sign: Schema.Literals(['positive', 'zero', 'negative']),
  representation: Schema.Literals(['exact_terminating', 'rounded_decimal']),
  absoluteErrorBound: exactDecimal,
  ratio: Schema.Struct({
    numerator: exactDecimal,
    denominator: exactDecimal,
    policy: Schema.String,
  }),
});

/** Capitalização conferida pelo núcleo; o valor sai com todas as recusas que se aplicam. */
export const incomeCapitalizationValuationSchema = Schema.Struct({
  contract: contractSchema,
  scheduleContract: contractSchema,
  precision: Schema.Struct({
    arithmetic: contractSchema,
    authoritative: Schema.String,
    display: Schema.String,
    divisionPolicy: Schema.String,
  }),
  monetaryBasis: monetaryBasisSchema,
  formation: Schema.Struct({
    rentalBasis: rentalBasisSchema,
    grossMonthlyRent: amountSchema,
    vacancyRate: exactDecimal,
    vacancyLoss: amountSchema,
    incomeAfterVacancy: amountSchema,
    defaultRate: exactDecimal,
    defaultLoss: amountSchema,
    incomeAfterLosses: amountSchema,
    expenses: Schema.Array(
      Schema.Struct({
        id: Schema.String,
        kind: incomeExpenseKindSchema,
        payer: incomePayerSchema,
        includedInNetIncome: Schema.Boolean,
        declared: amountSchema,
        deduction: amountSchema,
        recovery: amountSchema,
        netExpense: amountSchema,
      }),
    ),
    expenseTotal: amountSchema,
    recoveryTotal: amountSchema,
    netMonthlyIncome: amountSchema,
  }),
  stabilization: Schema.Struct({
    state: Schema.Literals(['declared', 'pending']),
    statement: Schema.String,
  }),
  temporalBasis: Schema.Struct({
    rate: declaredRateSchema,
    monthsCapitalized: Schema.Literals([1, 12]),
    capitalizedIncome: amountSchema,
  }),
  value: capitalizedValueSchema,
  pendingPremises: Schema.Array(Schema.String),
  refusals: Schema.Array(incomeRefusalSchema),
  adoptionEligible: Schema.Literal(false),
});

export type IncomeCapitalization = typeof incomeCapitalizationSchema.Type;
export type IncomeExpense = typeof incomeExpenseSchema.Type;
export type IncomeRecovery = typeof incomeRecoverySchema.Type;
export type IncomeRefusal = typeof incomeRefusalSchema.Type;
export type IncomeCapitalizationValuation = typeof incomeCapitalizationValuationSchema.Type;
