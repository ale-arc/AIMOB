import {Schema} from 'effect';
import {factorMeanIntervalContract,factorMeanIntervalFamily,factorMeanIntervalHistoricalContract,factorMeanIntervalHistoricalFamily} from './method-results.js';

/** Closed object: a field outside the published plan is refused, never ignored. */
function closed<const F extends Schema.Struct.Fields>(fields:F){
  return Schema.StructWithRest(Schema.Struct(fields),[Schema.Record(Schema.String,Schema.Unknown)]).check(Schema.makeFilter(value=>Object.keys(value).some(key=>!Object.hasOwn(fields,key))?'Campo fora do plano documental de fatores.':undefined));
}
/** Profile rules and frozen facts are read as published; the plan does not restate them. */
function open<const F extends Schema.Struct.Fields>(fields:F){
  return Schema.StructWithRest(Schema.Struct(fields),[Schema.Record(Schema.String,Schema.Unknown)]);
}
const uuid=Schema.String.check(Schema.isUUID());
const hash=Schema.String.check(Schema.isPattern(/^[a-f0-9]{64}$/));
const grade=Schema.Literals(['III','II','I']);
const reasons=Schema.Array(Schema.String).check(Schema.isMinLength(1));

/** Current documentary framing contract (urban-factor-documentary-framing 1.0.0). */
export const factorDocumentaryFramingContract={version:'1.0.0',sha256:'aabd768b1d31a1eded656fa5422e757b7e75ecacc7668f9115c825f248232347'} as const;
const item=<const I extends string,const K extends string,const E extends string>(id:I,key:K,evaluation:E)=>closed({
  id:Schema.Literal(id),key:Schema.Literal(key),evaluation:Schema.Literal(evaluation),
  state:Schema.Literals(['pending','computed_limited','not_enquadrado','unavailable']),
  candidateGrade:Schema.NullOr(grade),gradeCeiling:Schema.NullOr(grade),points:Schema.NullOr(Schema.Int.check(Schema.isBetween({minimum:1,maximum:3}))),
  facts:Schema.Record(Schema.String,Schema.Unknown),reasons,
}).check(Schema.makeFilter(value=>value.evaluation==='professional'&&(value.state!=='pending'||value.candidateGrade!==null||value.points!==null)?'Item profissional permanece pendente, sem classe nem pontos.':undefined));
const requirement=closed({key:Schema.String,state:Schema.Literal('pending'),reason:Schema.String});
/** Verified origin of the plan: the sealed execution, its revision, subject and profile. */
export const factorDocumentaryFramingSourceSchema=closed({
  executionId:uuid,appraisalId:uuid,subjectId:uuid,revision:Schema.Int.check(Schema.isGreaterThanOrEqualTo(1)),inputHash:hash,resultHash:hash,snapshotHash:hash,documentHash:hash,canonicalSampleHash:hash,
  meanIntervalContract:Schema.Union([factorMeanIntervalContract,factorMeanIntervalHistoricalContract].map(contract=>closed({version:Schema.Literal(contract.version),sha256:Schema.Literal(contract.sha256)}))),
  familyRef:Schema.Union([factorMeanIntervalFamily,factorMeanIntervalHistoricalFamily].map(family=>closed({familyId:Schema.Literal(family.familyId),familyVersion:Schema.Literal(family.familyVersion),familyHash:Schema.Literal(family.familyHash)}))),
  profile:closed({profileId:Schema.String,profileVersion:Schema.String,profileHash:hash,classification:Schema.String,label:Schema.String})});
export const factorDocumentaryFramingSchema=closed({
  contract:closed({version:Schema.Literal(factorDocumentaryFramingContract.version),sha256:Schema.Literal(factorDocumentaryFramingContract.sha256)}),
  classification:Schema.Literal('limited_documentary_framing'),
  source:factorDocumentaryFramingSourceSchema,
  table3:closed({referenceId:Schema.String,items:Schema.Tuple([
    item('1','characterization','professional'),item('2','effective_data_count','automatic'),
    item('3','market_data_identification','professional'),item('4','adjustment_interval','automatic')])}),
  table4:closed({referenceId:Schema.String,state:Schema.Literal('pending'),totalPoints:Schema.Null,finalGrade:Schema.Null,
    gradeRules:Schema.Record(grade,open({minimumPoints:Schema.Int,mandatoryItems:Schema.Array(Schema.String),mandatoryMinimumGrade:grade,otherItemsMinimumGrade:grade})),
    gradeIIIRequirements:Schema.Array(requirement),reason:Schema.String}),
  hypothetical:closed({state:Schema.Literal('hypothetical'),candidateGrade:Schema.NullOr(grade),assumedPoints:Schema.NullOr(Schema.Int.check(Schema.isBetween({minimum:1,maximum:12}))),
    assumptions:Schema.Array(Schema.String).check(Schema.isMinLength(1)),reason:Schema.String}),
  scientificQualification:open({status:Schema.Literals(['not_established','qualified_in_scope']),reasons}),
  eligibility:closed({foundation:Schema.Literal(false),precision:Schema.Literal(false),pointAdoption:Schema.Literal(false),intervalAdoption:Schema.Literal(false),reportConclusion:Schema.Literal(false),reasons}),
});
export type FactorDocumentaryFraming=typeof factorDocumentaryFramingSchema.Type;
