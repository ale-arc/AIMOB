import { Schema } from 'effect';
import { exactDecimalPattern } from './income-schedule.js';

/**
 * Fontes, áreas e composição do custo de reprodução das benfeitorias (C1,
 * `urban-cost-composition@1.0.0`). Valores e taxas atravessam o fio como decimais exatos em
 * texto, nunca como ponto flutuante. Terreno não é entrada nem saída deste contrato.
 */
const exactDecimal = Schema.String.check(Schema.isPattern(exactDecimalPattern));
const civilDate = Schema.String.check(Schema.isPattern(/^\d{4}-\d{2}-\d{2}$/));
const competence = Schema.String.check(Schema.isPattern(/^\d{4}-\d{2}$/));
const uuid = Schema.String.check(Schema.isUUID());
const sha256 = Schema.String.check(Schema.isPattern(/^[a-f0-9]{64}$/));
const evidenceIds = Schema.optionalKey(Schema.Array(uuid).pipe(Schema.mutable));

export const costDeclarationSchema = Schema.Struct({
  state: Schema.Literals(['declared', 'not_applicable', 'pending']),
  statement: Schema.String,
  evidenceIds,
});
export const costPriceSchema = Schema.Union([
  Schema.Struct({ state: Schema.Literal('declared'), value: exactDecimal }),
  Schema.Struct({ state: Schema.Literal('pending'), reason: Schema.String }),
]);
export const costBudgetRowSchema = Schema.Struct({
  id: Schema.String,
  serviceKey: Schema.String,
  code: Schema.String,
  description: Schema.String,
  unit: Schema.String,
  unitCost: costPriceSchema,
});
export const costCubRowSchema = Schema.Struct({
  id: Schema.String,
  standardProject: Schema.String,
  constructionStandard: Schema.String,
  series: Schema.String,
  unitCost: costPriceSchema,
});
export const costSourceDataSchema = Schema.Union([
  Schema.Struct({
    kind: Schema.Literal('budget'),
    rows: Schema.Array(costBudgetRowSchema).pipe(Schema.mutable),
  }),
  Schema.Struct({
    kind: Schema.Literal('cub'),
    rows: Schema.Array(costCubRowSchema).pipe(Schema.mutable),
  }),
]);
export const costImportLocaleSchema = Schema.Literals(['canonical', 'pt_br']);
export const costPublicationStateSchema = Schema.Literals(['included', 'excluded', 'pending']);
export const costSourceSchema = Schema.Struct({
  id: Schema.String,
  title: Schema.String,
  issuer: Schema.String,
  publication: Schema.String,
  issuedAt: Schema.optionalKey(civilDate),
  competence: Schema.optionalKey(competence),
  dateStatement: Schema.String,
  region: Schema.Struct({ state: Schema.String, municipality: Schema.optionalKey(Schema.String) }),
  chargeRegime: costDeclarationSchema,
  conditionsOfUse: Schema.String,
  evidenceIds,
  data: costSourceDataSchema,
  coverage: Schema.Array(
    Schema.Struct({ key: Schema.String, state: costPublicationStateSchema, statement: Schema.String }),
  ).pipe(Schema.mutable),
  import: Schema.optionalKey(
    Schema.Struct({
      fileName: Schema.String,
      sha256,
      sheet: Schema.String,
      locale: costImportLocaleSchema,
      mapping: Schema.Record(Schema.String, Schema.String),
      justification: Schema.String,
    }),
  ),
});

export const costTermSchema = Schema.Struct({
  state: Schema.Literals(['declared', 'not_applicable', 'pending']),
  value: Schema.optionalKey(exactDecimal),
  coverageKey: Schema.String,
  statement: Schema.String,
  evidenceIds,
});
export const costTreatmentSchema = Schema.Literals([
  'included_in_reference',
  'additional',
  'not_applicable',
  'pending',
]);
export const costCoverageItemSchema = Schema.Struct({
  key: Schema.String,
  treatment: costTreatmentSchema,
  statement: Schema.String,
  evidenceIds,
});
export const costRateRoleSchema = Schema.Literals([
  'administration',
  'construction_finance',
  'builder_remuneration',
  'bdi',
]);
export const costIncidenceSchema = Schema.Union([
  Schema.Struct({ state: Schema.Literal('not_applicable'), statement: Schema.String }),
  Schema.Struct({ state: Schema.Literal('pending'), statement: Schema.String }),
  Schema.Struct({
    state: Schema.Literal('declared'),
    rates: Schema.Array(
      Schema.Struct({
        role: costRateRoleSchema,
        base: Schema.Literals(['direct', 'previous']),
        term: costTermSchema,
      }),
    ).pipe(Schema.mutable),
  }),
]);
export const costBudgetLineSchema = Schema.Struct({
  id: Schema.String,
  serviceKey: Schema.String,
  quantity: exactDecimal,
  quantityBasis: costDeclarationSchema,
  unit: Schema.String,
  sourceId: Schema.String,
  rowId: Schema.String,
});
export const costAreaKindSchema = Schema.Literals(['real', 'useful', 'private', 'shared']);
export const costCoefficientOriginSchema = Schema.Literals([
  'calculated',
  'estimated',
  'normative_average',
]);
export const costEquivalentAreaSchema = Schema.Struct({
  id: Schema.String,
  kind: costAreaKindSchema,
  value: exactDecimal,
  coefficient: costPriceSchema,
  coefficientOrigin: costCoefficientOriginSchema,
  criterion: costDeclarationSchema,
  departure: costDeclarationSchema,
});
const common = {
  id: Schema.String,
  designation: Schema.String,
  scopeKeys: Schema.Array(Schema.String).pipe(Schema.mutable),
  coverage: Schema.Array(costCoverageItemSchema).pipe(Schema.mutable),
};
/** Campos do orçamento, também usados pelos orçamentos de recomposição da depreciação (C2). */
export const costBudgetFields = {
  ...common,
  lines: Schema.Array(costBudgetLineSchema).pipe(Schema.mutable),
  incidence: costIncidenceSchema,
};
export const costBudgetComponentSchema = Schema.Struct({
  method: Schema.Literal('budget'),
  ...costBudgetFields,
});
export const costCubComponentSchema = Schema.Struct({
  method: Schema.Literal('cub'),
  ...common,
  sourceId: Schema.String,
  rowId: Schema.String,
  matching: costDeclarationSchema,
  areas: Schema.Array(costEquivalentAreaSchema).pipe(Schema.mutable),
  additions: Schema.Struct({
    OE: costTermSchema,
    OI: costTermSchema,
    OFe: costTermSchema,
    OFd: costTermSchema,
  }),
  rates: Schema.Struct({ A: costTermSchema, F: costTermSchema, L: costTermSchema }),
});
export const costComponentSchema = Schema.Union([
  costBudgetComponentSchema,
  costCubComponentSchema,
]);
export const costCompositionSchema = Schema.Struct({
  currency: Schema.Literal('BRL'),
  baseDate: civilDate,
  sources: Schema.Array(costSourceSchema).pipe(Schema.mutable),
  components: Schema.Array(costComponentSchema).pipe(Schema.mutable),
});

export const costContractSchema = Schema.Struct({ version: Schema.String, sha256 });
export const costAmountSchema = Schema.Struct({ exact: exactDecimal, display2: exactDecimal });
const nullable = <S extends Schema.Top>(schema: S) => Schema.NullOr(schema);
const stageSchema = Schema.Struct({
  role: Schema.String,
  base: Schema.String,
  rate: exactDecimal,
  before: exactDecimal,
  after: exactDecimal,
});
export const costRefusalSchema = Schema.Literals([
  'contract_not_qualified',
  'sources_not_qualified',
  'pending_premises',
  'coverage_pending',
  'foundation_deduction_unreconciled',
  'reproduction_unavailable',
  'reproduction_is_not_reedition',
]);

/** Reprodução de um componente, com a memória do caminho escolhido. */
export const costComponentReproductionSchema = Schema.Struct({
  id: Schema.String,
  designation: Schema.String,
  scopeKeys: Schema.Array(Schema.String),
  budget: Schema.optionalKey(
    Schema.Struct({
      lines: Schema.Array(
        Schema.Struct({
          id: Schema.String,
          serviceKey: Schema.String,
          quantity: exactDecimal,
          unit: Schema.String,
          sourceId: Schema.String,
          rowId: Schema.String,
          unitCost: nullable(exactDecimal),
          amount: nullable(costAmountSchema),
        }),
      ),
      direct: nullable(costAmountSchema),
      incidence: Schema.Array(stageSchema),
    }),
  ),
  cub: Schema.optionalKey(
    Schema.Struct({
      sourceId: Schema.String,
      rowId: Schema.String,
      standardProject: Schema.String,
      constructionStandard: Schema.String,
      series: Schema.String,
      cub: nullable(exactDecimal),
      areas: Schema.Array(
        Schema.Struct({
          id: Schema.String,
          kind: costAreaKindSchema,
          measured: exactDecimal,
          coefficient: nullable(exactDecimal),
          coefficientOrigin: costCoefficientOriginSchema,
          equivalent: nullable(exactDecimal),
        }),
      ),
      equivalentArea: nullable(exactDecimal),
      base: nullable(costAmountSchema),
      incidence: Schema.Array(stageSchema),
      unitCost: nullable(
        Schema.Struct({
          amount: exactDecimal,
          display2: exactDecimal,
          exact: Schema.Boolean,
          numerator: exactDecimal,
          denominator: exactDecimal,
          policy: Schema.String,
        }),
      ),
    }),
  ),
  coverage: Schema.Array(costCoverageItemSchema),
  reproduction: nullable(costAmountSchema),
});

/** Reprodução conferida pelo núcleo; o valor sai com todas as recusas que se aplicam. */
export const costReproductionSchema = Schema.Struct({
  contract: costContractSchema,
  arithmetic: costContractSchema,
  currency: Schema.Literal('BRL'),
  baseDate: civilDate,
  scope: Schema.Literal('improvements_only'),
  components: Schema.Array(costComponentReproductionSchema),
  total: nullable(costAmountSchema),
  roundingAdjustment: nullable(exactDecimal),
  pendingPremises: Schema.Array(Schema.String),
  refusals: Schema.Array(costRefusalSchema),
  adoptionEligible: Schema.Literal(false),
});

export const costImportKindSchema = Schema.Literals(['budget', 'cub']);
export const costImportRequestSchema = Schema.Struct({
  kind: costImportKindSchema,
  locale: costImportLocaleSchema,
  rows: Schema.Array(Schema.Array(Schema.String)),
  mapping: Schema.Record(Schema.String, Schema.String),
});
export const costImportIssueCodeSchema = Schema.Literals([
  'blank_row',
  'missing_value',
  'missing_price',
  'invalid_price',
  'duplicate',
]);

/** Prévia da importação: o que entraria na fonte, sem alterar o caso. */
export const costImportPreviewSchema = Schema.Struct({
  data: costSourceDataSchema,
  issues: Schema.Array(
    Schema.Struct({ row: Schema.Number, code: costImportIssueCodeSchema, message: Schema.String }),
  ),
  totals: Schema.Struct({
    read: Schema.Number,
    accepted: Schema.Number,
    rejected: Schema.Number,
    blank: Schema.Number,
    pendingPrices: Schema.Number,
    declaredUnitCostSum: exactDecimal,
  }),
});

export type CostComposition = typeof costCompositionSchema.Type;
export type CostSource = typeof costSourceSchema.Type;
export type CostSourceData = typeof costSourceDataSchema.Type;
export type CostComponent = typeof costComponentSchema.Type;
export type CostBudgetComponent = typeof costBudgetComponentSchema.Type;
export type CostCubComponent = typeof costCubComponentSchema.Type;
export type CostDeclaration = typeof costDeclarationSchema.Type;
export type CostPrice = typeof costPriceSchema.Type;
export type CostTerm = typeof costTermSchema.Type;
export type CostCoverageItem = typeof costCoverageItemSchema.Type;
export type CostEquivalentArea = typeof costEquivalentAreaSchema.Type;
export type CostRefusal = typeof costRefusalSchema.Type;
export type CostReproduction = typeof costReproductionSchema.Type;
export type CostImportRequest = typeof costImportRequestSchema.Type;
export type CostImportPreview = typeof costImportPreviewSchema.Type;
