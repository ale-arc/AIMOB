import { Schema } from 'effect';
import {
  costAmountSchema,
  costCompositionSchema,
  costContractSchema,
  costDeclarationSchema,
  costPriceSchema,
} from './cost-composition.js';
import {
  costDepreciationSchema,
  costFoundationItemStateSchema,
  costFramingStateSchema,
  costReeditionSchema,
} from './cost-depreciation.js';
import { exactDecimalPattern } from './income-schedule.js';

/**
 * Método evolutivo (C3, `urban-cost-evolutive@1.0.0`): VI = (VT + CB) × FC por cenário. VT é o
 * terreno do avaliando, de decisão adotada nesta base ou de laudo externo documentado; CB é o
 * custo de reedição das benfeitorias; FC é o fator de comercialização. O primeiro cenário é a
 * referência dos demais. Valores atravessam o fio como decimais exatos em texto.
 */
const exactDecimal = Schema.String.check(Schema.isPattern(exactDecimalPattern));
const civilDate = Schema.String.check(Schema.isPattern(/^\d{4}-\d{2}-\d{2}$/));
const uuid = Schema.String.check(Schema.isUUID());
const sha256 = Schema.String.check(Schema.isPattern(/^[a-f0-9]{64}$/));
const evidenceIds = Schema.optionalKey(Schema.Array(uuid).pipe(Schema.mutable));
const grade = Schema.Literals([1, 2, 3]);
const nullableGrade = Schema.NullOr(grade);
const amount = Schema.NullOr(costAmountSchema);

/** Valor total de terreno adotado numa avaliação desta base, com os selos do registro. */
export const evolutiveAdoptedDecisionSchema = Schema.Struct({
  appraisalId: uuid,
  appraisalTitle: Schema.String,
  decisionId: uuid,
  decisionHash: sha256,
  executionId: uuid,
  resultHash: sha256,
  snapshotHash: sha256,
  subjectId: uuid,
  subjectDesignation: Schema.String,
  baseDate: civilDate,
  value: exactDecimal,
  foundationGrade: Schema.optionalKey(nullableGrade),
  professionalName: Schema.String,
  professionalRegistration: Schema.String,
});
export const evolutiveLandMethodSchema = Schema.Literals(['market_comparison', 'involutive']);
export const evolutiveExternalReportSchema = Schema.Struct({
  title: Schema.String,
  method: evolutiveLandMethodSchema,
  comparativeImpossibility: Schema.optionalKey(costDeclarationSchema),
  author: Schema.String,
  credential: Schema.String,
  baseDate: civilDate,
  area: costPriceSchema,
  amount: costPriceSchema,
  foundationGrade: Schema.optionalKey(nullableGrade),
  limitations: Schema.String,
  evidenceIds,
});
export const evolutiveLandOriginSchema = Schema.Union([
  Schema.Struct({
    kind: Schema.Literal('internal'),
    decision: evolutiveAdoptedDecisionSchema,
  }),
  Schema.Struct({ kind: Schema.Literal('external'), report: evolutiveExternalReportSchema }),
]);
export const evolutiveCompatibilitySchema = Schema.Struct({
  dimension: Schema.Literals([
    'property_identity',
    'right',
    'area',
    'condition',
    'purpose',
    'economic_nature',
  ]),
  state: Schema.Literals(['compatible', 'mismatch', 'pending']),
  statement: Schema.String,
  evidenceIds,
});
export const evolutiveDateUpdateSchema = Schema.Struct({
  indexOrResearch: Schema.String,
  period: Schema.String,
  formula: Schema.String,
  limits: Schema.String,
  updatedValue: costPriceSchema,
  evidenceIds,
});
export const evolutiveLandSchema = Schema.Struct({
  id: Schema.String,
  designation: Schema.String,
  origin: evolutiveLandOriginSchema,
  compatibility: Schema.Array(evolutiveCompatibilitySchema).pipe(Schema.mutable),
  update: Schema.optionalKey(evolutiveDateUpdateSchema),
});

export const evolutiveFactorNatureSchema = Schema.Literals(['inferred', 'justified', 'arbitrated']);
export const evolutiveFactorSchema = Schema.Struct({
  nature: evolutiveFactorNatureSchema,
  amount: costPriceSchema,
  statement: Schema.String,
  study: Schema.optionalKey(
    Schema.Struct({
      market: Schema.String,
      data: Schema.String,
      method: Schema.String,
      baseDate: civilDate,
      result: costPriceSchema,
      limits: Schema.String,
      author: costDeclarationSchema,
      evidenceIds,
    }),
  ),
  evidenceIds,
});

const improvementFields = {
  composition: costCompositionSchema,
  depreciation: costDepreciationSchema,
};
export const evolutiveImprovementsSchema = Schema.Union([
  Schema.Struct({ kind: Schema.Literal('case') }),
  Schema.Struct({ kind: Schema.Literal('own'), ...improvementFields }),
]);
export const evolutiveFoundationItemSchema = Schema.Struct({
  item: grade,
  state: costFoundationItemStateSchema,
  proposedGrade: Schema.optionalKey(nullableGrade),
  statement: Schema.String,
  evidenceIds,
});
export const evolutiveFoundationSchema = Schema.Struct({
  items: Schema.Array(evolutiveFoundationItemSchema).pipe(Schema.mutable),
  completeReport: costDeclarationSchema,
  nonFramingReview: costDeclarationSchema,
});
export const evolutiveScenarioSchema = Schema.Struct({
  id: Schema.String,
  name: Schema.String,
  justification: Schema.String,
  landId: Schema.String,
  improvements: evolutiveImprovementsSchema,
  commercialFactor: evolutiveFactorSchema,
  foundation: evolutiveFoundationSchema,
});
export const evolutiveChoiceSchema = Schema.Struct({
  scenarioId: Schema.String,
  justification: Schema.String,
  professionalName: Schema.String,
  professionalRegistration: Schema.String,
});
export const evolutiveTargetSchema = Schema.Struct({
  propertyIdentification: costDeclarationSchema,
  evaluatedRight: costDeclarationSchema,
  area: costPriceSchema,
  condition: costDeclarationSchema,
  purpose: costDeclarationSchema,
});
export const costEvolutiveSchema = Schema.Struct({
  target: evolutiveTargetSchema,
  lands: Schema.Array(evolutiveLandSchema).pipe(Schema.mutable),
  scenarios: Schema.Array(evolutiveScenarioSchema).pipe(Schema.mutable),
  choice: Schema.optionalKey(evolutiveChoiceSchema),
});

export const evolutiveRefusalSchema = Schema.Literals([
  'contract_not_qualified',
  'sources_not_qualified',
  'pending_premises',
  'land_mismatch',
  'land_date_not_reconciled',
  'land_not_documented',
  'land_unavailable',
  'reedition_refused',
  'reedition_unavailable',
  'factor_unavailable',
  'foundation_not_established',
  'non_framing_not_reviewed',
]);
export const evolutiveChangedPremiseSchema = Schema.Literals([
  'land',
  'reproduction',
  'depreciation',
  'commercial_factor',
]);
export const evolutiveAdoptionRefusalSchema = Schema.Literals([
  'contract_not_qualified',
  'no_choice',
  'chosen_scenario_refused',
]);
/** Estados da Tabela 7 mais o nível proposto acima do que as fontes sustentam. */
export const evolutiveFramingStateSchema = Schema.Literals([
  ...costFramingStateSchema.literals,
  'exceeds_sources',
]);
/** Cenário calculado pelo núcleo; o valor sai com todas as recusas que se aplicam a ele. */
export const evolutiveScenarioResultSchema = Schema.Struct({
  id: Schema.String,
  name: Schema.String,
  justification: Schema.String,
  landId: Schema.String,
  landDesignation: Schema.String,
  landValue: amount,
  reeditionValue: amount,
  commercialFactor: Schema.NullOr(exactDecimal),
  factorNature: evolutiveFactorNatureSchema,
  base: amount,
  baseRoundingAdjustment: Schema.NullOr(exactDecimal),
  value: amount,
  changedPremises: Schema.Array(evolutiveChangedPremiseSchema),
  differenceFromReference: amount,
  foundation: Schema.Struct({
    profile: Schema.String,
    qualified: Schema.Boolean,
    items: Schema.Array(
      Schema.Struct({
        item: grade,
        topic: Schema.Literals(['land_value', 'reedition_cost', 'commercial_factor']),
        state: costFoundationItemStateSchema,
        proposedGrade: nullableGrade,
        supportedGrade: nullableGrade,
        declaredPoints: nullableGrade,
        statement: Schema.String,
      }),
    ),
    table11: Schema.Struct({
      state: evolutiveFramingStateSchema,
      candidateGrade: Schema.NullOr(Schema.Literals(['I', 'II', 'III'])),
      declaredTotalPoints: Schema.NullOr(Schema.Number),
      completeReportDeclared: Schema.Boolean,
      nonFramingReviewed: Schema.Boolean,
    }),
  }),
  pendingPremises: Schema.Array(Schema.String),
  refusals: Schema.Array(evolutiveRefusalSchema),
  memory: Schema.Struct({
    land: evolutiveLandSchema,
    commercialFactor: evolutiveFactorSchema,
    improvements: Schema.Struct(improvementFields),
    reedition: costReeditionSchema,
  }),
});
export const evolutiveAnalysisSchema = Schema.Struct({
  contract: costContractSchema,
  arithmetic: costContractSchema,
  currency: Schema.Literal('BRL'),
  baseDate: civilDate,
  inputHash: sha256,
  target: evolutiveTargetSchema,
  scenarios: Schema.Array(evolutiveScenarioResultSchema),
  adoption: Schema.Struct({
    choice: Schema.NullOr(evolutiveChoiceSchema),
    chosenValue: amount,
    chosenScenarioRefusals: Schema.Array(evolutiveRefusalSchema),
    refusals: Schema.Array(evolutiveAdoptionRefusalSchema),
    adoptionEligible: Schema.Boolean,
  }),
});
/** Análise de uma revisão selada com as identidades e os selos que o laudo transcreve. */
export const evolutiveReportSchema = Schema.Struct({
  assemblyVersion: Schema.String,
  state: Schema.Literals(['evidence_draft', 'adoption_record']),
  appraisalId: uuid,
  revision: Schema.Int,
  documentHash: sha256,
  engineVersion: Schema.String,
  analysis: evolutiveAnalysisSchema,
  resultHash: sha256,
});

export type CostEvolutive = typeof costEvolutiveSchema.Type;
export type EvolutiveTarget = typeof evolutiveTargetSchema.Type;
export type EvolutiveAdoptedDecision = typeof evolutiveAdoptedDecisionSchema.Type;
export type EvolutiveExternalReport = typeof evolutiveExternalReportSchema.Type;
export type EvolutiveLandMethod = typeof evolutiveLandMethodSchema.Type;
export type EvolutiveLand = typeof evolutiveLandSchema.Type;
export type EvolutiveCompatibility = typeof evolutiveCompatibilitySchema.Type;
export type EvolutiveDateUpdate = typeof evolutiveDateUpdateSchema.Type;
export type EvolutiveFactor = typeof evolutiveFactorSchema.Type;
export type EvolutiveFactorNature = typeof evolutiveFactorNatureSchema.Type;
export type EvolutiveFoundation = typeof evolutiveFoundationSchema.Type;
export type EvolutiveFoundationItem = typeof evolutiveFoundationItemSchema.Type;
export type EvolutiveScenario = typeof evolutiveScenarioSchema.Type;
export type EvolutiveChoice = typeof evolutiveChoiceSchema.Type;
export type EvolutiveRefusal = typeof evolutiveRefusalSchema.Type;
export type EvolutiveChangedPremise = typeof evolutiveChangedPremiseSchema.Type;
export type EvolutiveAdoptionRefusal = typeof evolutiveAdoptionRefusalSchema.Type;
export type EvolutiveFramingState = typeof evolutiveFramingStateSchema.Type;
export type EvolutiveScenarioResult = typeof evolutiveScenarioResultSchema.Type;
export type EvolutiveReport = typeof evolutiveReportSchema.Type;
