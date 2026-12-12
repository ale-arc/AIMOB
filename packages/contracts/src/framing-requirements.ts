import {Schema} from 'effect';

/**
 * Review requirements by relevance (`urban-inference-review`), frozen by the engine in
 * the regression result. The seal itself is verified by the engine and the core; here the
 * transport checks shape, the pinned contract and internal coherence.
 */
const text=Schema.String.check(Schema.isPattern(/\S/));
const hash=Schema.String.check(Schema.isPattern(/^[a-f0-9]{64}$/));
const texts=Schema.Array(text);
const procedure=Schema.Literals(['graphical','manual','statistical']);
const procedures=Schema.Array(procedure);
const openStruct=<const F extends Schema.Struct.Fields>(fields:F)=>Schema.StructWithRest(Schema.Struct(fields),[Schema.Record(Schema.String,Schema.Unknown)]);
/** Sealed by results before #79: every family admits only the graphical and manual procedures. */
export const HISTORICAL_REVIEW_CONTRACT={version:'1.0.0',sha256:'950f95b15ed7b56ecc53d2a11432fc302597167c9613fdfb3aef4428880290d2'} as const;
/** Current: the autocorrelation family admits the statistical procedure over the qualified BG LM(1). */
export const REVIEW_CONTRACT={version:'1.1.0',sha256:'a49c1c776fb2ac261998ea1b25892325263db62c8dfe908b61c863b21fd0dac0'} as const;
export const reviewContractSchema=Schema.Union([
  Schema.Struct({version:Schema.Literal(HISTORICAL_REVIEW_CONTRACT.version),sha256:Schema.Literal(HISTORICAL_REVIEW_CONTRACT.sha256)}),
  Schema.Struct({version:Schema.Literal(REVIEW_CONTRACT.version),sha256:Schema.Literal(REVIEW_CONTRACT.sha256)}),
]);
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
const qualifiedTest=(evidence:typeof reviewEvidenceSchema.Type)=>
  evidence.executionStatus==='completed'&&evidence.inferentialStatus==='qualified'&&evidence.qualificationStatus==='qualified';
/**
 * The statistical procedure needs the current contract and the qualified BG LM(1) of the
 * autocorrelation family, as its own evidence and with the same seal the frozen signal carries.
 */
function statisticalProcedureError(contract:typeof reviewContractSchema.Type,family:typeof reviewFamilySchema.Type):string|undefined{
  const signal=contract.version===REVIEW_CONTRACT.version&&family.key==='autocorrelation'
    ?family.signals.find(({key})=>key==='breusch_godfrey_lm1')?.evidenceRefs.find(qualifiedTest):undefined;
  const statistical=family.evidenceRefs.filter(evidence=>evidence.allowedProcedures.includes('statistical'));
  const declared=statistical.length>0||family.allowedProcedures.includes('statistical');
  if(!signal)return declared?`${family.label}: procedimento estatístico sem teste qualificado que o protocolo de revisão ${contract.version} admita.`:undefined;
  return family.allowedProcedures.includes('statistical')&&statistical.length===1
    &&statistical.every(evidence=>qualifiedTest(evidence)&&evidence.path===signal.path&&evidence.sha256===signal.sha256)
    ?undefined:`${family.label}: procedimento estatístico divergente do teste qualificado congelado.`;
}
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
    const error=statisticalProcedureError(requirements.contract,family);if(error)return error;
    if(family.relevance==='normative_requirement'&&!family.required)return 'Obrigação normativa não pode ser opcional.';
  }
  return undefined;
}));
export type ReviewRequirements=typeof runtimeReviewRequirementsSchema.Type;
export type ReviewFamily=typeof reviewFamilySchema.Type;
export type ReviewEvidence=typeof reviewEvidenceSchema.Type;
export type ReviewOutcome=typeof reviewOutcomeSchema.Type;
