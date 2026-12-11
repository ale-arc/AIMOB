import {Schema} from 'effect';

/**
 * Review requirements by relevance (`urban-inference-review@1.0.0`), frozen by the engine in
 * the regression result. The seal itself is verified by the engine and the core; here the
 * transport checks shape, the pinned contract and internal coherence.
 */
const text=Schema.String.check(Schema.isPattern(/\S/));
const hash=Schema.String.check(Schema.isPattern(/^[a-f0-9]{64}$/));
const texts=Schema.Array(text);
const procedure=Schema.Literals(['graphical','manual','statistical']);
const procedures=Schema.Array(procedure);
const openStruct=<const F extends Schema.Struct.Fields>(fields:F)=>Schema.StructWithRest(Schema.Struct(fields),[Schema.Record(Schema.String,Schema.Unknown)]);
export const reviewContractSchema=Schema.Struct({version:Schema.Literal('1.0.0'),sha256:Schema.Literal('950f95b15ed7b56ecc53d2a11432fc302597167c9613fdfb3aef4428880290d2')});
export const reviewRequirementsRefSchema=Schema.Struct({contract:reviewContractSchema,requirementsHash:hash});
export const reviewEvidenceRefSchema=Schema.Struct({id:text,sha256:hash});
export const reviewOutcomeSchema=Schema.Struct({status:Schema.Literals(['accepted','pending','rejected']),blockingReasons:texts});
export const reviewEvidenceSchema=Schema.Struct({
  id:text,path:text,sha256:hash,method:text,variant:Schema.NullOr(text),
  executionStatus:Schema.Literals(['completed','unavailable']),
  inferentialStatus:Schema.Literals(['qualified','unqualified','descriptive','not_applicable']),
  qualificationStatus:Schema.Literals(['qualified','not_established']),allowedProcedures:procedures,
});
export const reviewSignalSchema=Schema.Struct({
  key:Schema.Literals(['koenker','white','koenker_white_discordance','durbin_watson_screening','breusch_godfrey_candidate','breusch_godfrey_lm1']),
  classification:Schema.Literals(['conditional_hypothesis','conditional_comparison','descriptive_screening','candidate_mathematical']),
  status:Schema.Literals(['rejected','not_rejected','alert','no_alert','unavailable','discordance','agreement']),
  reason:text,evidenceRefs:Schema.Array(reviewEvidenceSchema),
});
export const reviewFamilySchema=Schema.Struct({
  key:Schema.Literals(['normality','homoscedasticity','influence','autocorrelation','multicollinearity','outliers','robust_comparison']),
  label:text,relevance:Schema.Literals(['normative_requirement','relevant_signal','optional_complement']),
  required:Schema.Boolean,reason:text,referenceIds:texts,allowedProcedures:procedures,evidenceRefs:Schema.Array(reviewEvidenceSchema),signals:Schema.Array(reviewSignalSchema),
});
export const runtimeReviewRequirementsSchema=Schema.Struct({
  contract:reviewContractSchema,requirementsHash:hash,
  profile:openStruct({profileId:text,profileVersion:text,profileHash:hash}),
  policy:Schema.Unknown,
  allowedReferenceIds:texts,families:Schema.Array(reviewFamilySchema),
}).check(Schema.makeFilter(requirements=>{
  if(new Set(requirements.families.map(family=>family.key)).size!==requirements.families.length)return 'Famílias de conferência duplicadas.';
  for(const family of requirements.families){
    if(family.referenceIds.some(reference=>!requirements.allowedReferenceIds.includes(reference)))return 'Referência de conferência fora do escopo congelado.';
    if(family.evidenceRefs.some(evidence=>evidence.allowedProcedures.some(value=>!family.allowedProcedures.includes(value))))return 'Procedimento da evidência fora da família congelada.';
    if(family.relevance==='normative_requirement'&&!family.required)return 'Obrigação normativa não pode ser opcional.';
  }
  return undefined;
}));
export type ReviewRequirements=typeof runtimeReviewRequirementsSchema.Type;
export type ReviewFamily=typeof reviewFamilySchema.Type;
export type ReviewEvidence=typeof reviewEvidenceSchema.Type;
export type ReviewOutcome=typeof reviewOutcomeSchema.Type;
