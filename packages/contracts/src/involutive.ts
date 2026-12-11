import { Schema } from 'effect';
import {
  capitalizationRateSchema,
  discountRateSchema,
  exactDecimalPattern,
  incomeSourceSchema,
  monetaryBasisSchema,
} from './income-schedule.js';
import {
  contractSchema,
  dcfPrecisionSchema,
  discountRateViewSchema,
  incomeAmountSchema,
  incomeDcfRefusalSchema,
  incomeExitExpenseSchema,
  publishedSchema,
  residualLineSchema,
} from './income-dcf.js';

/**
 * Método involutivo com aquisição linear do terreno (R4, `urban-involutive@1.0.0`). O terreno é a
 * incógnita: `V0 = P / (1 + Σ αt·DFt)`. Valores, quantidades e coeficientes atravessam o fio como
 * decimais exatos em texto; nunca como número de ponto flutuante.
 */
const exactDecimal = Schema.String.check(Schema.isPattern(exactDecimalPattern));
const civilDate = Schema.String.check(Schema.isPattern(/^\d{4}-\d{2}-\d{2}$/));
const month = Schema.Int;

export const involutiveUnitSchema = Schema.Literals(['un', 'm2']);
/** Terreno, financiamento e lucro do empreendedor não são categorias de orçamento. */
export const involutiveBudgetKindSchema = Schema.Literals([
  'construction',
  'infrastructure',
  'marketing',
  'operation_tax',
  'reinvestment',
]);
export const involutiveProductSchema = Schema.Struct({
  id: Schema.String,
  designation: Schema.String,
  unit: involutiveUnitSchema,
  totalQuantity: exactDecimal,
  unitPrice: exactDecimal,
  source: incomeSourceSchema,
});
export const involutiveBudgetSchema = Schema.Struct({
  id: Schema.String,
  kind: involutiveBudgetKindSchema,
  description: Schema.String,
  scopeKeys: Schema.Array(Schema.String).pipe(Schema.mutable),
  amount: exactDecimal,
  source: incomeSourceSchema,
});
export const involutiveSaleSchema = Schema.Struct({
  id: Schema.String,
  month,
  productId: Schema.String,
  quantity: exactDecimal,
  source: incomeSourceSchema,
});
export const involutivePaymentSchema = Schema.Struct({
  id: Schema.String,
  month,
  budgetId: Schema.String,
  amount: exactDecimal,
  source: incomeSourceSchema,
});
export const involutiveChargeSchema = Schema.Struct({
  id: Schema.String,
  month,
  coefficient: exactDecimal,
  source: incomeSourceSchema,
});
export const involutiveResidualSchema = Schema.Union([
  Schema.Struct({
    kind: Schema.Literal('remaining_stock_sale'),
    exitExpenses: Schema.Array(incomeExitExpenseSchema).pipe(Schema.mutable),
    source: incomeSourceSchema,
  }),
  Schema.Struct({
    kind: Schema.Literal('post_horizon_capitalization'),
    retainedProductIds: Schema.Array(Schema.String).pipe(Schema.mutable),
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
export const involutiveSchema = Schema.Struct({
  monetaryBasis: monetaryBasisSchema,
  horizonMonths: Schema.Int,
  discountRate: discountRateSchema,
  project: Schema.Struct({
    declaration: Schema.String,
    source: incomeSourceSchema,
    products: Schema.Array(involutiveProductSchema).pipe(Schema.mutable),
    budgets: Schema.Array(involutiveBudgetSchema).pipe(Schema.mutable),
  }),
  sales: Schema.Array(involutiveSaleSchema).pipe(Schema.mutable),
  payments: Schema.Array(involutivePaymentSchema).pipe(Schema.mutable),
  residual: involutiveResidualSchema,
  acquisitionCharges: Schema.Array(involutiveChargeSchema).pipe(Schema.mutable),
});

/** Involutivo conferido pelo núcleo; o valor do terreno sai com todas as recusas que se aplicam. */
export const involutiveValuationSchema = Schema.Struct({
  contract: contractSchema,
  precision: dcfPrecisionSchema,
  monetaryBasis: monetaryBasisSchema,
  horizonMonths: Schema.Int,
  discountRate: discountRateViewSchema,
  periods: Schema.Array(
    Schema.Struct({
      month,
      kind: Schema.Literals(['initial', 'end_of_month']),
      instant: civilDate,
      discountExponentMonths: Schema.Int,
      revenue: incomeAmountSchema,
      payments: incomeAmountSchema,
      netCashFlow: incomeAmountSchema,
      discountFactor: publishedSchema,
      presentValue: publishedSchema,
    }),
  ),
  stock: Schema.Array(
    Schema.Struct({
      productId: Schema.String,
      unit: involutiveUnitSchema,
      totalQuantity: exactDecimal,
      soldQuantity: exactDecimal,
      remainingQuantity: exactDecimal,
    }),
  ),
  residual: residualLineSchema,
  development: Schema.Struct({
    flowsPresentValue: publishedSchema,
    residualPresentValue: publishedSchema,
    presentValue: publishedSchema,
  }),
  acquisition: Schema.Struct({
    equation: Schema.String,
    charges: Schema.Array(
      Schema.Struct({
        id: Schema.String,
        month,
        coefficient: exactDecimal,
        discountFactor: publishedSchema,
        weightedCoefficient: publishedSchema,
      }),
    ),
    weightedCoefficientSum: publishedSchema,
    denominator: publishedSchema,
    chargesPresentValue: publishedSchema,
    reconciliation: publishedSchema,
  }),
  value: publishedSchema,
  pendingPremises: Schema.Array(Schema.String),
  refusals: Schema.Array(incomeDcfRefusalSchema),
  adoptionEligible: Schema.Literal(false),
});

export type Involutive = typeof involutiveSchema.Type;
export type InvolutiveProduct = typeof involutiveProductSchema.Type;
export type InvolutiveBudget = typeof involutiveBudgetSchema.Type;
export type InvolutiveSale = typeof involutiveSaleSchema.Type;
export type InvolutivePayment = typeof involutivePaymentSchema.Type;
export type InvolutiveCharge = typeof involutiveChargeSchema.Type;
export type InvolutiveResidual = typeof involutiveResidualSchema.Type;
export type InvolutiveValuation = typeof involutiveValuationSchema.Type;
