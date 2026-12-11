import { Schema } from 'effect';

/**
 * Premissas monetárias e cronograma de renda (R1, `urban-income-schedule@1.0.0`). Valores e taxas
 * atravessam o fio como decimais exatos em texto; nunca como número de ponto flutuante.
 */
export const exactDecimalPattern = /^-?(0|[1-9][0-9]*)(\.[0-9]{1,28})?$/;
const exactDecimal = Schema.String.check(Schema.isPattern(exactDecimalPattern));
const civilDate = Schema.String.check(Schema.isPattern(/^\d{4}-\d{2}-\d{2}$/));
const uuid = Schema.String.check(Schema.isUUID());
const sha256 = Schema.String.check(Schema.isPattern(/^[a-f0-9]{64}$/));

export const incomeRegimeSchema = Schema.Literals(['real', 'nominal']);
export const incomeRatePeriodSchema = Schema.Literals(['monthly', 'annual']);
export const monetaryBasisSchema = Schema.Struct({
  currency: Schema.Literal('BRL'),
  baseDate: civilDate,
  regime: incomeRegimeSchema,
});
export const incomeSourceSchema = Schema.Struct({
  state: Schema.Literals(['declared', 'pending']),
  statement: Schema.String,
  ascertainedAt: Schema.optionalKey(civilDate),
  evidenceIds: Schema.optionalKey(Schema.Array(uuid).pipe(Schema.mutable)),
});
const rateFields = {
  value: exactDecimal,
  period: incomeRatePeriodSchema,
  regime: incomeRegimeSchema,
  source: incomeSourceSchema,
};
export const capitalizationRateSchema = Schema.Struct(rateFields);
export const discountRateSchema = Schema.Struct({
  ...rateFields,
  nonpositiveJustification: Schema.optionalKey(incomeSourceSchema),
});
export const incomeScheduleSchema = Schema.Struct({
  monetaryBasis: monetaryBasisSchema,
  horizonMonths: Schema.Int,
  initialFlow: exactDecimal,
  monthlyFlows: Schema.Array(exactDecimal).pipe(Schema.mutable),
  flowsSource: incomeSourceSchema,
  discountRate: Schema.optionalKey(discountRateSchema),
  capitalizationRate: Schema.optionalKey(capitalizationRateSchema),
});

const contractSchema = Schema.Struct({ version: Schema.String, sha256 });
const amountSchema = Schema.Struct({ exact: exactDecimal, display2: exactDecimal });
const checkedRateSchema = Schema.Struct({
  value: exactDecimal,
  period: incomeRatePeriodSchema,
  regime: incomeRegimeSchema,
  nonpositive: Schema.Boolean,
});
/** Cronograma conferido pelo núcleo; não qualifica fontes nem habilita adoção. */
export const incomeScheduleProjectionSchema = Schema.Struct({
  contract: contractSchema,
  precision: Schema.Struct({
    arithmetic: contractSchema,
    authoritative: Schema.String,
    display: Schema.String,
    divisionPolicy: Schema.String,
  }),
  monetaryBasis: monetaryBasisSchema,
  horizonMonths: Schema.Int,
  periods: Schema.Array(
    Schema.Struct({
      month: Schema.Int,
      kind: Schema.Literals(['initial', 'end_of_month']),
      instant: civilDate,
      discountExponentMonths: Schema.Int,
      amount: amountSchema,
    }),
  ),
  years: Schema.Array(
    Schema.Struct({
      year: Schema.Int,
      firstMonth: Schema.Int,
      lastMonth: Schema.Int,
      complete: Schema.Boolean,
      total: amountSchema,
    }),
  ),
  totals: Schema.Struct({ initial: amountSchema, monthly: amountSchema, undiscounted: amountSchema }),
  rates: Schema.Struct({
    discount: Schema.NullOr(checkedRateSchema),
    capitalization: Schema.NullOr(checkedRateSchema),
  }),
  pendingPremises: Schema.Array(Schema.String),
  adoptionEligible: Schema.Literal(false),
});

export type IncomeSchedule = typeof incomeScheduleSchema.Type;
export type IncomeSource = typeof incomeSourceSchema.Type;
export type IncomeScheduleProjection = typeof incomeScheduleProjectionSchema.Type;
