import {Schema} from 'effect';
import {factorSanitationCriterion,factorSanitationPreviewContract} from './method-results.js';
import {runtimeAppraisalSchema} from './runtime.js';

/** Closed object: a field outside the published F4 contract is refused, never ignored. */
function closed<const F extends Schema.Struct.Fields>(fields:F){
  return Schema.StructWithRest(Schema.Struct(fields),[Schema.Record(Schema.String,Schema.Unknown)]).check(Schema.makeFilter(value=>Object.keys(value).some(key=>!Object.hasOwn(fields,key))?'Campo fora do contrato de julgamento da amostra.':undefined));
}
/** Stored fact documents may carry more facts than the client reads. */
function open<const F extends Schema.Struct.Fields>(fields:F){
  return Schema.StructWithRest(Schema.Struct(fields),[Schema.Record(Schema.String,Schema.Unknown)]);
}
const uuid=Schema.String.check(Schema.isUUID());
const hash=Schema.String.check(Schema.isPattern(/^[a-f0-9]{64}$/));
const roundIndex=Schema.Int.check(Schema.isBetween({minimum:1,maximum:64}));
const elementId=Schema.String.check(Schema.isNonEmpty());
/** Same rule as the core: 10 to 4000 non-whitespace characters. */
export function hasIndividualReason(value:string){
  const count=Array.from(value).filter(character=>!/\s/u.test(character)).length;
  return count>=10&&count<=4000;
}
const justification=Schema.String.check(Schema.makeFilter(value=>hasIndividualReason(value)?undefined:'Cada ato exige justificativa de 10 a 4000 caracteres não brancos.'));

export const factorSampleJudgmentsContract={version:'1.0.0',sha256:'a2fe1f0a51f113237343d9f8b9658a994ac9e54baeb772c94dca3f7d859bb3fa'} as const;
const contractSchema=closed({version:Schema.Literal(factorSampleJudgmentsContract.version),sha256:Schema.Literal(factorSampleJudgmentsContract.sha256)});
export const factorSampleHeadSchema=closed({revision:Schema.Int.check(Schema.isBetween({minimum:1,maximum:2147483647})),documentHash:hash});
export const factorSamplePriorExclusionSchema=Schema.Union([
  closed({kind:Schema.Literal('f4_act'),actId:uuid,hash}),
  closed({kind:Schema.Literal('audited_revision'),revision:Schema.Int.check(Schema.isBetween({minimum:2,maximum:2147483647})),documentHash:hash}),
  closed({kind:Schema.Literal('audited_baseline'),revision:Schema.Literal(1),documentHash:hash}),
]);
export type FactorSamplePriorExclusion=typeof factorSamplePriorExclusionSchema.Type;
const professionalRef=closed({credentialId:uuid,credentialHash:hash});
/** Only a human review of the observation is admitted; no statistical criterion is qualified. */
export const factorSampleBasisSchema=closed({kind:Schema.Literal('observation_review'),evidenceRefs:Schema.Array(closed({evidenceId:uuid,sha256:hash}))});
const previewRef=closed({executionId:uuid,inputHash:hash,snapshotHash:hash,resultHash:hash,
  sanitationPreviewContract:closed({version:Schema.Literal(factorSanitationPreviewContract.version),sha256:Schema.Literal(factorSanitationPreviewContract.sha256)}),
  criterionRef:closed({criterionId:Schema.Literal(factorSanitationCriterion.criterionId),criterionVersion:Schema.Literal(factorSanitationCriterion.criterionVersion),criterionHash:Schema.Literal(factorSanitationCriterion.criterionHash)}),
  initialStateHash:hash});
export const factorSampleCursorSchema=closed({preview:previewRef,continuedFrom:Schema.NullOr(closed({receiptId:uuid,hash})),confirmedPrefixCount:Schema.Int.check(Schema.isBetween({minimum:0,maximum:64}))});
const decision=closed({roundIndex,elementId,inputStateHash:hash,outputStateHash:hash,basis:factorSampleBasisSchema,justification});
const common={contract:contractSchema,idempotencyKey:uuid,subjectId:uuid,expectedHead:factorSampleHeadSchema,professional:professionalRef};
export const factorSampleJudgmentCommandSchema=Schema.Union([
  closed({...common,kind:Schema.Literal('apply_prefix'),cursor:factorSampleCursorSchema,decisions:Schema.Array(decision).check(Schema.isMinLength(1),Schema.isMaxLength(64))}),
  closed({...common,kind:Schema.Literal('retain_next'),cursor:factorSampleCursorSchema,roundIndex,elementId,inputStateHash:hash,basis:factorSampleBasisSchema,justification}),
  closed({...common,kind:Schema.Literal('reintroduce'),elementId,priorExclusion:factorSamplePriorExclusionSchema,basis:factorSampleBasisSchema,justification}),
]);
export type FactorSampleJudgmentCommand=typeof factorSampleJudgmentCommandSchema.Type;

/** Local profile declaration that signs the acts; it does not prove professional standing. */
export const factorProfessionalDeclarationSchema=closed({credentialId:uuid,credentialHash:hash,professionalName:Schema.String,registration:Schema.String});
export type FactorProfessionalDeclaration=typeof factorProfessionalDeclarationSchema.Type;

const professionalFacts=open({professionalName:Schema.String,registration:Schema.String});
export const factorSampleActFactSchema=closed({id:uuid,hash,document:open({
  id:uuid,appraisalId:uuid,subjectId:uuid,receiptId:uuid,actOrder:Schema.Int,recordedAt:Schema.String,
  elementId,action:Schema.Literals(['exclude','retain','reintroduce']),justification:Schema.String,
  professionalFacts,priorExclusion:Schema.NullOr(Schema.Unknown),
})});
export type FactorSampleActFact=typeof factorSampleActFactSchema.Type;
export const factorSampleReceiptFactSchema=closed({id:uuid,hash,document:open({
  id:uuid,appraisalId:uuid,subjectId:uuid,recordedAt:Schema.String,commandHash:hash,
  kind:Schema.Literals(['apply_prefix','retain_next','reintroduce']),
  beforeHead:factorSampleHeadSchema,afterHead:factorSampleHeadSchema,
  prefixBefore:Schema.NullOr(Schema.Int),prefixAfter:Schema.NullOr(Schema.Int),
  cursorState:Schema.Literals(['open','closed']),
  previewRef:Schema.NullOr(open({executionId:uuid})),
  actRefs:Schema.Array(closed({id:uuid,hash})),professionalFacts,
})});
export type FactorSampleReceiptFact=typeof factorSampleReceiptFactSchema.Type;
export const factorSampleJudgmentOutcomeSchema=closed({appraisal:runtimeAppraisalSchema,receipt:factorSampleReceiptFactSchema,acts:Schema.Array(factorSampleActFactSchema)});
export type FactorSampleJudgmentOutcome=typeof factorSampleJudgmentOutcomeSchema.Type;
