import { Schema } from 'effect';
import { regressionMethodResultSchema,modelSearchMethodResultSchema,factorsExecutionResultSchema } from './method-results.js';
import { factorPreparationSchema } from './runtime-factor-sources.js';
import { coherenceVerdictSchema } from './model-behavior.js';
import { supportNoteSchema } from './runtime-support.js';
import {runtimeInferenceScopeSchema} from './runtime-inference-scope.js';
import {runtimeRetransformationSchema} from './runtime-retransformation.js';
import {runtimeModelSearchSchema,runtimeSearchSelectionSchema} from './runtime-model-search.js';
import { runtimeSampleImportRecordSchema } from './runtime-import-mapping.js';
import { incomeScheduleSchema } from './income-schedule.js';
import { incomeCapitalizationSchema } from './income-capitalization.js';
import { incomeDcfSchema } from './income-dcf.js';
import { involutiveSchema } from './involutive.js';
import { incomeScenariosSchema } from './income-scenarios.js';
import { costCompositionSchema } from './cost-composition.js';
import { costDepreciationSchema } from './cost-depreciation.js';
import { costEvolutiveSchema } from './cost-evolutive.js';
import {runtimeRequesterSchema,runtimeStatementSchema,runtimeSubjectDossierSchema,runtimeEvidenceSchema,runtimeScaleSchema} from './runtime-dossier.js';

const uuid = Schema.String.check(Schema.isUUID());
const values = Schema.Record(Schema.String, Schema.Finite);
const jsonObject = Schema.Record(Schema.String, Schema.Unknown);
const textValues = Schema.Record(Schema.String, Schema.String);
/** Derivação calculada pelo núcleo: codificação binária (indicadora) ou interação (produto). */
export const runtimeDerivationSchema = Schema.Union([
  Schema.Struct({kind:Schema.Literal('indicator'),source:Schema.String,category:Schema.String}),
  Schema.Struct({kind:Schema.Literal('product'),factors:Schema.Array(Schema.String).pipe(Schema.mutable)}),
]);
export const runtimeVariableSchema = Schema.Struct({
  key:Schema.String,label:Schema.String,unit:Schema.String,
  representation:Schema.Literals(['quantitative','dichotomous','proxy','allocated_code','adjusted_code','text']),
  scale:Schema.optionalKey(runtimeScaleSchema),
  description:Schema.optionalKey(Schema.String),
  distribution:Schema.optionalKey(Schema.Literals(['discrete','continuous'])),
  decimals:Schema.optionalKey(Schema.Int),
  expectedSign:Schema.optionalKey(Schema.Literals(['positive','negative','indeterminate'])),
  signJustification:Schema.optionalKey(Schema.String),
  derivation:Schema.optionalKey(runtimeDerivationSchema),
});
export const runtimeGroupingSchema = Schema.Struct({
  key:Schema.String,label:Schema.String,source:Schema.optionalKey(Schema.String),reference:Schema.optionalKey(Schema.String),
  members:Schema.Array(Schema.String).pipe(Schema.mutable),
});
export const runtimeSubjectSchema = Schema.Struct({id:uuid,designation:Schema.String,values,textValues:Schema.optionalKey(textValues),dossier:Schema.optionalKey(runtimeSubjectDossierSchema)});
export const runtimeComparableSchema = Schema.Struct({
  id:Schema.String,values,textValues:Schema.optionalKey(textValues),excluded:Schema.Boolean,justification:Schema.String,source:Schema.String,
  collectedAt:Schema.optionalKey(Schema.String),
  dataNature:Schema.optionalKey(Schema.Literals(['offer','transaction','assessment','other'])),
  address:Schema.optionalKey(Schema.String),observedLocally:Schema.optionalKey(Schema.Boolean),
  photoEvidenceIds:Schema.optionalKey(Schema.Array(uuid).pipe(Schema.mutable)),
  sanitation:Schema.optionalKey(Schema.Struct({
    executionId:uuid,sampleHash:Schema.String,criterion:Schema.String,
    statistic:Schema.optionalKey(Schema.Finite),threshold:Schema.optionalKey(Schema.Finite),
  })),
});
export const runtimeDocumentSchema = Schema.Struct({
  title:Schema.String,purpose:Schema.String,objective:Schema.String,baseDate:Schema.String,
  dependent:runtimeVariableSchema,
  variables:Schema.Array(runtimeVariableSchema).pipe(Schema.mutable),
  subjects:Schema.Array(runtimeSubjectSchema).pipe(Schema.mutable),
  sample:Schema.Array(runtimeComparableSchema).pipe(Schema.mutable),
  independentVariables:Schema.Array(Schema.String).pipe(Schema.mutable),
  transformations:Schema.Record(Schema.String,Schema.String),
  dependentTransformation:Schema.String,confidenceLevel:Schema.Finite,
  methodJustification:Schema.optionalKey(Schema.String),
  factors:Schema.NullOr(jsonObject),
  factorPreparation:Schema.optionalKey(factorPreparationSchema),
  requester:Schema.optionalKey(runtimeRequesterSchema),
  marketDiagnosis:Schema.optionalKey(runtimeStatementSchema),
  sharedAssumptions:Schema.optionalKey(runtimeStatementSchema),
  sharedLimitations:Schema.optionalKey(runtimeStatementSchema),
  evidence:Schema.optionalKey(Schema.Array(runtimeEvidenceSchema).pipe(Schema.mutable)),
  dependentCategory:Schema.optionalKey(Schema.Literals(['total','unit'])),
  baseVariable:Schema.optionalKey(Schema.String),
  groupings:Schema.optionalKey(Schema.Array(runtimeGroupingSchema).pipe(Schema.mutable)),
  interactionVerification:Schema.optionalKey(Schema.String),
  modelCoherence:Schema.optionalKey(Schema.Array(coherenceVerdictSchema).pipe(Schema.mutable)),
  supportNotes:Schema.optionalKey(Schema.Array(supportNoteSchema).pipe(Schema.mutable)),
  inferenceScope:Schema.optionalKey(runtimeInferenceScopeSchema),
  retransformation:Schema.optionalKey(runtimeRetransformationSchema),
  modelSearch:Schema.optionalKey(runtimeModelSearchSchema),
  searchSelection:Schema.optionalKey(runtimeSearchSelectionSchema),
  sampleImports:Schema.optionalKey(Schema.Array(runtimeSampleImportRecordSchema)),
  incomeSchedule:Schema.optionalKey(incomeScheduleSchema),
  incomeCapitalization:Schema.optionalKey(incomeCapitalizationSchema),
  incomeDcf:Schema.optionalKey(incomeDcfSchema),
  involutive:Schema.optionalKey(involutiveSchema),
  incomeScenarios:Schema.optionalKey(incomeScenariosSchema),
  costComposition:Schema.optionalKey(costCompositionSchema),
  costDepreciation:Schema.optionalKey(costDepreciationSchema),
  costEvolutive:Schema.optionalKey(costEvolutiveSchema),
});
/** Complemento total/unitário derivado na leitura da execução; informativo, nunca adotado. */
export const runtimeConversionSchema = Schema.Struct({
  subjectId:uuid,designation:Schema.String,modeledCategory:Schema.Literals(['total','unit']),modeledValue:Schema.Finite,modeledUnit:Schema.String,
  baseVariable:Schema.String,baseLabel:Schema.String,baseValue:Schema.Finite,baseUnit:Schema.String,
  derivedCategory:Schema.Literals(['total','unit']),derivedValue:Schema.Finite,formula:Schema.String,
});
/** Concordância informativa entre o sinal declarado e o estimado, calculada pelo núcleo. */
export const runtimeSignCheckSchema = Schema.Struct({
  variable:Schema.String,expected:Schema.Literals(['positive','negative']),agrees:Schema.Boolean,
  /** Sinal indefinido na escala original (transformação não monótona sobre a amostra). */
  unavailableReason:Schema.optionalKey(Schema.String),
});
export const runtimeAppraisalSchema = Schema.Struct({
  id:uuid,document:runtimeDocumentSchema,revision:Schema.Int,
  documentHash:Schema.String,sampleHash:Schema.optionalKey(Schema.String),createdAt:Schema.optionalKey(Schema.String),updatedAt:Schema.String,
});
const executionFields = {
  id:uuid,appraisalId:uuid,revision:Schema.Int,
  status:Schema.Literals(['completed','failed']),
  inputHash:Schema.String,snapshotHash:Schema.String,engineVersion:Schema.optionalKey(Schema.String),resultHash:Schema.NullOr(Schema.String),
  error:Schema.NullOr(Schema.String),createdAt:Schema.String,
  completedAt:Schema.optionalKey(Schema.NullOr(Schema.String)),
  conversions:Schema.optionalKey(Schema.Array(runtimeConversionSchema)),
  signChecks:Schema.optionalKey(Schema.Array(runtimeSignCheckSchema)),
};
export const runtimeExecutionSchema=Schema.Union([
  Schema.Struct({...executionFields,method:Schema.Literal('regression'),result:Schema.NullOr(regressionMethodResultSchema)}),
  Schema.Struct({...executionFields,method:Schema.Literal('model-search'),result:Schema.NullOr(modelSearchMethodResultSchema)}),
  Schema.Struct({...executionFields,method:Schema.Literal('factors'),result:Schema.NullOr(factorsExecutionResultSchema)}),
]);
export type RuntimeDocument=typeof runtimeDocumentSchema.Type;
export type RuntimeAppraisal=typeof runtimeAppraisalSchema.Type;
/**
 * Item da listagem de avaliações: a avaliação conferida contra o selo, ou o incidente de
 * integridade da que diverge dele. O incidente leva só a identidade e o motivo; o conteúdo lido
 * nunca sai do núcleo (ADR 0049).
 */
export const runtimeAppraisalListItemSchema = Schema.Union([
  Schema.Struct({ kind: Schema.Literal('verified'), appraisal: runtimeAppraisalSchema }),
  Schema.Struct({ kind: Schema.Literal('integrityIncident'), appraisalId: uuid, reason: Schema.String }),
]);
export type RuntimeAppraisalListItem=typeof runtimeAppraisalListItemSchema.Type;
export type RuntimeExecution=typeof runtimeExecutionSchema.Type;
