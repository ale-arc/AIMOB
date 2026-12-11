import { Schema } from 'effect';
import { capitalizedValueSchema, declaredRateSchema } from './income-capitalization.js';
import {
  capitalizationRateSchema,
  exactDecimalPattern,
  incomeSourceSchema,
  monetaryBasisSchema,
} from './income-schedule.js';

/**
 * Fluxo de caixa descontado mensal e residual (R3, `urban-income-dcf@1.0.0`). Desconta o cronograma
 * da R1 com sua taxa de desconto; só o encerramento do horizonte é premissa própria. Valores e taxas
 * atravessam o fio como decimais exatos em texto; nunca como número de ponto flutuante.
 */
const exactDecimal = Schema.String.check(Schema.isPattern(exactDecimalPattern));
const civilDate = Schema.String.check(Schema.isPattern(/^\d{4}-\d{2}-\d{2}$/));
const sha256 = Schema.String.check(Schema.isPattern(/^[a-f0-9]{64}$/));

export const incomeExitExpenseSchema = Schema.Struct({
  id: Schema.String,
  amount: exactDecimal,
  source: incomeSourceSchema,
});
export const incomeResidualSchema = Schema.Union([
  Schema.Struct({
    kind: Schema.Literal('sale'),
    grossSalePrice: exactDecimal,
    saleSource: incomeSourceSchema,
    exitExpenses: Schema.Array(incomeExitExpenseSchema).pipe(Schema.mutable),
  }),
  Schema.Struct({
    kind: Schema.Literal('post_horizon_capitalization'),
    monthlyNetIncome: Schema.Array(exactDecimal).pipe(Schema.mutable),
    incomeSource: incomeSourceSchema,
    stabilization: incomeSourceSchema,
    exitCapitalizationRate: capitalizationRateSchema,
  }),
  Schema.Struct({
    kind: Schema.Literal('none_justified'),
    justification: incomeSourceSchema,
  }),
]);
export const incomeDcfSchema = Schema.Struct({ residual: incomeResidualSchema });

export const contractSchema = Schema.Struct({ version: Schema.String, sha256 });
export const incomeAmountSchema = Schema.Struct({ exact: exactDecimal, display2: exactDecimal });
const amountSchema = incomeAmountSchema;
const signSchema = Schema.Literals(['positive', 'zero', 'negative']);
/** Grandeza publicada do DCF: valor, sinal sustentado e limite de erro absoluto declarado. */
export const publishedSchema = Schema.Struct({
  amount: exactDecimal,
  display2: Schema.optionalKey(exactDecimal),
  sign: signSchema,
  representation: Schema.Literals(['exact_terminating', 'rounded_decimal', 'algebraic_bracket']),
  absoluteErrorBound: exactDecimal,
});
export const incomeDcfRefusalSchema = Schema.Literals([
  'contract_not_qualified',
  'pending_premises',
  'nonpositive_discount_rate',
  'stabilization_not_demonstrated',
  'nonpositive_value',
]);
const residualFormationSchema = Schema.Union([
  Schema.Struct({
    kind: Schema.Literal('sale'),
    grossSalePrice: amountSchema,
    exitExpenses: Schema.Array(Schema.Struct({ id: Schema.String, amount: amountSchema })),
    exitExpenseTotal: amountSchema,
    netSale: amountSchema,
  }),
  Schema.Struct({
    kind: Schema.Literal('post_horizon_capitalization'),
    firstMonth: Schema.Int,
    lastMonth: Schema.Int,
    monthlyNetIncome: Schema.Array(amountSchema),
    annualNetIncome: amountSchema,
    exitCapitalizationRate: declaredRateSchema,
    capitalized: capitalizedValueSchema,
  }),
  Schema.Struct({ kind: Schema.Literal('none_justified'), statement: Schema.String }),
]);

/** Política numérica do desconto mensal racional, comum ao DCF e ao involutivo. */
export const dcfPrecisionSchema = Schema.Struct({
  income: Schema.Struct({
    arithmetic: contractSchema,
    authoritative: Schema.String,
    display: Schema.String,
    divisionPolicy: Schema.String,
  }),
  rational: Schema.String,
  rootScale: Schema.Int,
  maxIntermediateBits: Schema.Int,
});
/** Taxa de desconto como declarada e suas equivalentes efetivas mensal e anual. */
export const discountRateViewSchema = Schema.Struct({
  declared: declaredRateSchema,
  nonpositive: Schema.Boolean,
  effectiveMonthly: publishedSchema,
  effectiveAnnual: publishedSchema,
  conversion: Schema.Literals(['exact_rational', 'algebraic_root_bracket']),
  rootScale: Schema.Int,
});
/** Residual realizado no fim de H, com o fator do último fluxo e separado dele. */
export const residualLineSchema = Schema.Struct({
  month: Schema.Int,
  instant: civilDate,
  discountExponentMonths: Schema.Int,
  formation: residualFormationSchema,
  discountFactor: publishedSchema,
  presentValue: publishedSchema,
});

/** DCF conferido pelo núcleo; o valor sai com todas as recusas que se aplicam. */
export const incomeDcfValuationSchema = Schema.Struct({
  contract: contractSchema,
  scheduleContract: contractSchema,
  precision: dcfPrecisionSchema,
  monetaryBasis: monetaryBasisSchema,
  horizonMonths: Schema.Int,
  discountRate: discountRateViewSchema,
  periods: Schema.Array(
    Schema.Struct({
      month: Schema.Int,
      kind: Schema.Literals(['initial', 'end_of_month']),
      instant: civilDate,
      discountExponentMonths: Schema.Int,
      cashFlow: amountSchema,
      discountFactor: publishedSchema,
      presentValue: publishedSchema,
    }),
  ),
  residual: residualLineSchema,
  reconciliation: Schema.Struct({
    flowsPresentValue: publishedSchema,
    residualPresentValue: publishedSchema,
    sumOfDisplayedLines: exactDecimal,
    displayRoundingAdjustment: exactDecimal,
  }),
  value: publishedSchema,
  pendingPremises: Schema.Array(Schema.String),
  refusals: Schema.Array(incomeDcfRefusalSchema),
  adoptionEligible: Schema.Literal(false),
});

export type IncomeDcf = typeof incomeDcfSchema.Type;
export type IncomeResidual = typeof incomeResidualSchema.Type;
export type IncomeExitExpense = typeof incomeExitExpenseSchema.Type;
export type IncomeDcfRefusal = typeof incomeDcfRefusalSchema.Type;
export type IncomeDcfValuation = typeof incomeDcfValuationSchema.Type;
export type IncomePublished = typeof publishedSchema.Type;
export type IncomeResidualLine = typeof residualLineSchema.Type;
