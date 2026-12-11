import { Schema } from 'effect';
import {
  incomeCapitalizationSchema,
  incomeCapitalizationValuationSchema,
} from './income-capitalization.js';
import { contractSchema, incomeDcfSchema, incomeDcfValuationSchema } from './income-dcf.js';
import { exactDecimalPattern, incomeScheduleSchema, incomeSourceSchema } from './income-schedule.js';
import { involutiveSchema, involutiveValuationSchema } from './involutive.js';

/**
 * Cenários, sensibilidades e escolha da renda e do involutivo (R5, `urban-income-scenarios@1.0.0`).
 * O base é a própria declaração da família no caso; adverso, favorável e cada sensibilidade trazem
 * premissas completas da mesma família. Nenhum cenário tem probabilidade, e nenhuma média é
 * calculada. Valores atravessam o fio como decimais exatos em texto.
 */
const exactDecimal = Schema.String.check(Schema.isPattern(exactDecimalPattern));
const sha256 = Schema.String.check(Schema.isPattern(/^[a-f0-9]{64}$/));
const uuid = Schema.String.check(Schema.isUUID());

export const incomeScenarioFamilySchema = Schema.Literals(['capitalization', 'dcf', 'involutive']);
export const incomeScenarioRoleSchema = Schema.Literals(['base', 'adverse', 'favorable']);
export const economicNatureKindSchema = Schema.Literals([
  'urban_property',
  'hypothetical_urban_land',
  'autonomous_enterprise',
]);
export const incomeScenarioDimensionSchema = Schema.Literals([
  'rate',
  'rent_or_price',
  'vacancy',
  'default',
  'cost',
  'recovery',
  'cash_flows',
  'absorption',
  'timing',
  'residual',
  'acquisition',
]);
export const incomeAdoptionRefusalSchema = Schema.Literals([
  'contract_not_qualified',
  'no_choice',
  'no_sensitivity',
  'part4_required',
  'chosen_scenario_refused',
]);

export const incomeScenarioPremisesSchema = Schema.Union([
  Schema.Struct({
    family: Schema.Literal('capitalization'),
    capitalization: incomeCapitalizationSchema,
  }),
  Schema.Struct({
    family: Schema.Literal('dcf'),
    schedule: incomeScheduleSchema,
    dcf: incomeDcfSchema,
  }),
  Schema.Struct({ family: Schema.Literal('involutive'), involutive: involutiveSchema }),
]);
export const alternativeScenarioSchema = Schema.Struct({
  name: Schema.String,
  justification: Schema.String,
  premises: incomeScenarioPremisesSchema,
});
export const incomeSensitivitySchema = Schema.Struct({
  id: Schema.String,
  dimension: incomeScenarioDimensionSchema,
  justification: Schema.String,
  premises: incomeScenarioPremisesSchema,
});
export const incomeScenarioChoiceSchema = Schema.Struct({
  scenario: incomeScenarioRoleSchema,
  justification: Schema.String,
  professionalName: Schema.String,
  professionalRegistration: Schema.String,
});
export const economicNatureSchema = Schema.Struct({
  kind: economicNatureKindSchema,
  source: incomeSourceSchema,
});
export const incomeScenariosSchema = Schema.Struct({
  family: incomeScenarioFamilySchema,
  economicNature: economicNatureSchema,
  base: Schema.Struct({ name: Schema.String, justification: Schema.String }),
  adverse: alternativeScenarioSchema,
  favorable: alternativeScenarioSchema,
  sensitivities: Schema.Array(incomeSensitivitySchema).pipe(Schema.mutable),
  choice: Schema.optionalKey(incomeScenarioChoiceSchema),
});

const signSchema = Schema.Literals(['positive', 'zero', 'negative']);
/** Valor publicado pela família, como ela o publicou. */
export const scenarioPublishedSchema = Schema.Struct({
  amount: exactDecimal,
  display2: Schema.optionalKey(exactDecimal),
  sign: signSchema,
  representation: Schema.Literals(['exact_terminating', 'rounded_decimal', 'algebraic_bracket']),
  absoluteErrorBound: exactDecimal,
});
/** Diferença exata para o base; sinal `null` quando o erro das pontas cobre o zero. */
export const scenarioDifferenceSchema = Schema.Struct({
  amount: exactDecimal,
  display2: Schema.optionalKey(exactDecimal),
  sign: Schema.NullOr(signSchema),
  absoluteErrorBound: exactDecimal,
});
const memorySchema = Schema.Union([
  incomeCapitalizationValuationSchema,
  incomeDcfValuationSchema,
  involutiveValuationSchema,
]);
export const scenarioResultSchema = Schema.Struct({
  role: incomeScenarioRoleSchema,
  name: Schema.String,
  justification: Schema.String,
  changedPremises: Schema.Array(Schema.String),
  value: scenarioPublishedSchema,
  differenceFromBase: Schema.optionalKey(scenarioDifferenceSchema),
  refusals: Schema.Array(Schema.String),
  pendingPremises: Schema.Array(Schema.String),
  memory: memorySchema,
});
export const sensitivityResultSchema = Schema.Struct({
  id: Schema.String,
  dimension: incomeScenarioDimensionSchema,
  justification: Schema.String,
  changedPremises: Schema.Array(Schema.String),
  value: scenarioPublishedSchema,
  differenceFromBase: scenarioDifferenceSchema,
  refusals: Schema.Array(Schema.String),
  memory: memorySchema,
});
export const incomeScenarioAnalysisSchema = Schema.Struct({
  contract: contractSchema,
  family: incomeScenarioFamilySchema,
  familyContract: contractSchema,
  economicNature: economicNatureSchema,
  inputHash: sha256,
  scenarios: Schema.Array(scenarioResultSchema),
  sensitivities: Schema.Array(sensitivityResultSchema),
  supportedDimensions: Schema.Array(incomeScenarioDimensionSchema),
  examinedDimensions: Schema.Array(incomeScenarioDimensionSchema),
  pendingDimensions: Schema.Array(incomeScenarioDimensionSchema),
  adoption: Schema.Struct({
    choice: Schema.optionalKey(incomeScenarioChoiceSchema),
    chosenValue: Schema.optionalKey(scenarioPublishedSchema),
    chosenScenarioRefusals: Schema.Array(Schema.String),
    refusals: Schema.Array(incomeAdoptionRefusalSchema),
    adoptionEligible: Schema.Boolean,
  }),
});
/** Análise de uma revisão selada com as identidades e os selos que o laudo transcreve. */
export const incomeScenarioReportSchema = Schema.Struct({
  assemblyVersion: Schema.String,
  state: Schema.Literals(['evidence_draft', 'adoption_record']),
  appraisalId: uuid,
  revision: Schema.Int,
  documentHash: sha256,
  engineVersion: Schema.String,
  analysis: incomeScenarioAnalysisSchema,
  resultHash: sha256,
});

export type IncomeScenarios = typeof incomeScenariosSchema.Type;
export type IncomeScenarioFamily = typeof incomeScenarioFamilySchema.Type;
export type IncomeScenarioRole = typeof incomeScenarioRoleSchema.Type;
export type IncomeScenarioDimension = typeof incomeScenarioDimensionSchema.Type;
export type IncomeScenarioPremises = typeof incomeScenarioPremisesSchema.Type;
export type IncomeSensitivity = typeof incomeSensitivitySchema.Type;
export type IncomeScenarioChoice = typeof incomeScenarioChoiceSchema.Type;
export type EconomicNatureKind = typeof economicNatureKindSchema.Type;
export type IncomeAdoptionRefusal = typeof incomeAdoptionRefusalSchema.Type;
export type ScenarioPublished = typeof scenarioPublishedSchema.Type;
export type ScenarioDifference = typeof scenarioDifferenceSchema.Type;
export type IncomeScenarioReport = typeof incomeScenarioReportSchema.Type;
