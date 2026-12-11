import { Schema } from 'effect';
import {
  costAmountSchema,
  costBudgetFields,
  costComponentReproductionSchema,
  costContractSchema,
  costDeclarationSchema,
  costPriceSchema,
} from './cost-composition.js';
import { exactDecimalPattern } from './income-schedule.js';

/**
 * Depreciação e base de reedição das benfeitorias (C2, `urban-cost-depreciation@1.0.0`). Deduz
 * a perda da reprodução da composição do mesmo caso: por coeficiente documentado (D=R−VR,
 * P=D×d) ou pela via analítica (orçamentos de recomposição). Valores e taxas atravessam o fio
 * como decimais exatos em texto. Terreno não é entrada nem é depreciado.
 */
const exactDecimal = Schema.String.check(Schema.isPattern(exactDecimalPattern));
const civilDate = Schema.String.check(Schema.isPattern(/^\d{4}-\d{2}-\d{2}$/));
const uuid = Schema.String.check(Schema.isUUID());
const evidenceIds = Schema.optionalKey(Schema.Array(uuid).pipe(Schema.mutable));
const strings = Schema.Array(Schema.String).pipe(Schema.mutable);
const nullable = <S extends Schema.Top>(schema: S) => Schema.NullOr(schema);

export const costTechnicalDatumSchema = Schema.Union([
  Schema.Struct({
    state: Schema.Literal('declared'),
    value: exactDecimal,
    unit: Schema.Literal('years'),
    statement: Schema.String,
    evidenceIds,
  }),
  Schema.Struct({ state: Schema.Literal('not_applicable'), statement: Schema.String, evidenceIds }),
  Schema.Struct({ state: Schema.Literal('pending'), statement: Schema.String, evidenceIds }),
]);
export const costDepreciationMemorySchema = Schema.Struct({
  homogeneity: costDeclarationSchema,
  cause: costDeclarationSchema,
  inspection: costDeclarationSchema,
  age: costTechnicalDatumSchema,
  usefulLife: costTechnicalDatumSchema,
  condition: costDeclarationSchema,
  hypotheses: costDeclarationSchema,
  basis: costDeclarationSchema,
});
export const costCoefficientKindSchema = Schema.Literals(['loss_rate', 'remaining_coefficient']);
export const costInclusionStateSchema = Schema.Literals(['excluded', 'included', 'pending']);
export const costCoefficientApproachSchema = Schema.Struct({
  method: Schema.Literal('documented_coefficient'),
  residual: Schema.Struct({ amount: costPriceSchema, basis: costDeclarationSchema }),
  coefficient: Schema.Struct({
    kind: costCoefficientKindSchema,
    amount: costPriceSchema,
    source: costDeclarationSchema,
  }),
});
export const costAnalyticalApproachSchema = Schema.Struct({
  method: Schema.Literal('analytical'),
  recompositionIds: strings,
  inclusion: Schema.Struct({
    state: costInclusionStateSchema,
    statement: Schema.String,
    evidenceIds,
  }),
  scopeMap: Schema.Array(
    Schema.Struct({
      recompositionId: Schema.String,
      reproductionScopeKeys: strings,
      basis: costDeclarationSchema,
    }),
  ).pipe(Schema.mutable),
});
export const costApproachSchema = Schema.Union([
  costCoefficientApproachSchema,
  costAnalyticalApproachSchema,
]);
export const costDepreciationTreatmentSchema = Schema.Struct({
  id: Schema.String,
  componentIds: strings,
  memory: costDepreciationMemorySchema,
  approach: costApproachSchema,
});
export const costFoundationItemStateSchema = Schema.Literals([
  'pending',
  'not_met',
  'not_applicable',
  'declared',
]);
export const costFoundationItemSchema = Schema.Struct({
  item: Schema.Literals([1, 2, 3]),
  state: costFoundationItemStateSchema,
  proposedGrade: Schema.optionalKey(Schema.NullOr(Schema.Literals([1, 2, 3]))),
  componentIds: strings,
  statement: Schema.String,
  evidenceIds,
});
export const costFoundationReviewSchema = Schema.Struct({
  items: Schema.Array(costFoundationItemSchema).pipe(Schema.mutable),
  completeReport: costDeclarationSchema,
  nonFramingReview: costDeclarationSchema,
});
/** Recomposição: orçamento de serviços precificado nas fontes da composição, nunca CUB. */
export const costRecompositionSchema = Schema.Struct(costBudgetFields);
export const costDepreciationSchema = Schema.Struct({
  treatments: Schema.Array(costDepreciationTreatmentSchema).pipe(Schema.mutable),
  recompositions: Schema.Array(costRecompositionSchema).pipe(Schema.mutable),
  foundation: costFoundationReviewSchema,
});

export const costReeditionRefusalSchema = Schema.Literals([
  'contract_not_qualified',
  'sources_not_qualified',
  'reproduction_refused',
  'pending_premises',
  'reedition_unavailable',
]);
export const costFramingStateSchema = Schema.Literals([
  'pending',
  'unsupported_not_applicable',
  'not_enquadrado_candidate',
  'declared_candidate',
]);
const detailSchema = Schema.Union([
  Schema.Struct({
    method: Schema.Literal('documented_coefficient'),
    residual: nullable(costAmountSchema),
    depreciableBase: nullable(costAmountSchema),
    kind: costCoefficientKindSchema,
    provided: nullable(exactDecimal),
    lossRate: nullable(exactDecimal),
  }),
  Schema.Struct({
    method: Schema.Literal('analytical'),
    recompositions: Schema.Array(costComponentReproductionSchema),
    recompositionTotal: nullable(costAmountSchema),
  }),
]);

/** Custo de reedição conferido pelo núcleo; o valor sai com todas as recusas que se aplicam. */
export const costReeditionSchema = Schema.Struct({
  contract: costContractSchema,
  arithmetic: costContractSchema,
  currency: Schema.Literal('BRL'),
  baseDate: civilDate,
  scope: Schema.Literal('improvements_only'),
  treatments: Schema.Array(
    Schema.Struct({
      id: Schema.String,
      componentIds: Schema.Array(Schema.String),
      scopeKeys: Schema.Array(Schema.String),
      reproduction: nullable(costAmountSchema),
      detail: detailSchema,
      loss: nullable(costAmountSchema),
      reedition: nullable(costAmountSchema),
    }),
  ),
  total: nullable(costAmountSchema),
  roundingAdjustment: nullable(exactDecimal),
  foundation: Schema.Struct({
    profile: Schema.String,
    scopeComponentIds: Schema.Array(Schema.String),
    scopeComplete: Schema.Boolean,
    qualified: Schema.Literal(false),
    items: Schema.Array(
      Schema.Struct({
        item: Schema.Literals([1, 2, 3]),
        topic: Schema.Literals(['direct_cost', 'bdi_indirects', 'depreciation']),
        state: costFoundationItemStateSchema,
        proposedGrade: nullable(Schema.Literals([1, 2, 3])),
        declaredPoints: nullable(Schema.Literals([1, 2, 3])),
        scopeComplete: Schema.Boolean,
        componentIds: Schema.Array(Schema.String),
        statement: Schema.String,
        evidenceIds: Schema.optionalKey(Schema.Array(uuid)),
      }),
    ),
    table7: Schema.Struct({
      state: costFramingStateSchema,
      candidateGrade: nullable(Schema.Literals(['I', 'II', 'III'])),
      declaredTotalPoints: nullable(Schema.Number),
      completeReportDeclared: Schema.Boolean,
      nonFramingReview: costDeclarationSchema,
    }),
  }),
  pendingPremises: Schema.Array(Schema.String),
  refusals: Schema.Array(costReeditionRefusalSchema),
  adoptionEligible: Schema.Literal(false),
});

export type CostDepreciation = typeof costDepreciationSchema.Type;
export type CostDepreciationTreatment = typeof costDepreciationTreatmentSchema.Type;
export type CostDepreciationMemory = typeof costDepreciationMemorySchema.Type;
export type CostTechnicalDatum = typeof costTechnicalDatumSchema.Type;
export type CostApproach = typeof costApproachSchema.Type;
export type CostRecomposition = typeof costRecompositionSchema.Type;
export type CostFoundationReview = typeof costFoundationReviewSchema.Type;
export type CostFoundationItem = typeof costFoundationItemSchema.Type;
export type CostReedition = typeof costReeditionSchema.Type;
export type CostReeditionRefusal = typeof costReeditionRefusalSchema.Type;
