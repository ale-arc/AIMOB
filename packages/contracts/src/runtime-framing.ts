import {Schema} from 'effect';
import {methodJsonSchema} from './method-results.js';
import {reviewEvidenceRefSchema,reviewOutcomeSchema,reviewRequirementsRefSchema,runtimeReviewRequirementsSchema} from './framing-requirements.js';

const grade=Schema.NullOr(Schema.Literals(['I','II','III']));
const optionalNumber=Schema.optionalKey(Schema.NullOr(Schema.Finite));
export const framingItemSchema=Schema.Struct({
  id:Schema.String,key:Schema.String,evaluation:Schema.Literals(['automatic','professional']),
  status:Schema.String,candidate_grade:grade,points:Schema.Finite,reference_id:Schema.String,
  observed:Schema.optionalKey(methodJsonSchema),criteria:Schema.optionalKey(Schema.Record(Schema.String,Schema.String)),
  required_by_grade:Schema.optionalKey(Schema.Record(Schema.String,Schema.Finite)),
  requirement_by_grade:Schema.optionalKey(Schema.Record(Schema.String,Schema.String)),
});
export const framingSubjectSchema=Schema.Struct({
  subject_property_id:Schema.String,candidate_grade:grade,points:Schema.Finite,is_final:Schema.Boolean,
  reference_id:Schema.String,items:Schema.Array(framingItemSchema),
  automatic_foundation_ceiling:Schema.optionalKey(grade),maximum_possible_points:Schema.optionalKey(Schema.Finite),
  precision:Schema.Struct({grade,state:Schema.String,reason:Schema.NullOr(Schema.String),reference_id:Schema.String,relative_width:Schema.NullOr(Schema.Finite),confidence_level:Schema.Finite}),
});
export const runtimeFramingEvidenceSchema=Schema.Struct({
  profile:Schema.Struct({profileId:Schema.String,profileVersion:Schema.String,profileHash:Schema.String,classification:Schema.String,label:Schema.String}),
  is_final:Schema.Boolean,overall_grade:grade,classification:Schema.String,pending_professional_review:Schema.Boolean,
  subjects:Schema.Array(framingSubjectSchema),robust_comparison:methodJsonSchema,normative_warning:Schema.String,
});
export const framingProjectionSchema=Schema.Struct({
  subject_property_id:Schema.optionalKey(Schema.NullOr(Schema.String)),point_estimate:Schema.Finite,
  extrapolation_grade:grade,extrapolation_reason:Schema.optionalKey(Schema.String),
  simultaneous_value_variation_percent:optionalNumber,
  extrapolations:Schema.Array(Schema.Struct({
    variable:Schema.String,value:Schema.Finite,sample_minimum:Schema.Finite,sample_maximum:Schema.Finite,
    extrapolated:Schema.Boolean,representation_restriction_met:Schema.Boolean,characteristic_limit_met:Schema.Boolean,
    frontier_characteristic:Schema.NullOr(Schema.Finite),frontier_value:Schema.NullOr(Schema.Finite),
    value_variation_percent:Schema.NullOr(Schema.Finite),unavailable_reason:Schema.NullOr(Schema.String),
  })),
});
export const runtimeFramingReviewSchema=Schema.Struct({
  id:Schema.String,appraisalId:Schema.optionalKey(Schema.String),executionId:Schema.optionalKey(Schema.String),
  subjectId:Schema.optionalKey(Schema.String),hash:Schema.String,createdAt:Schema.optionalKey(Schema.String),
  document:Schema.StructWithRest(Schema.Struct({
    executionId:Schema.String,subjectId:Schema.String,resultHash:Schema.String,snapshotHash:Schema.String,profileHash:Schema.String,
    actorId:Schema.String,recordedAt:Schema.String,professionalName:Schema.String,professionalRegistration:Schema.String,
    requirementsRef:Schema.optionalKey(reviewRequirementsRefSchema),reviewRequirements:Schema.optionalKey(runtimeReviewRequirementsSchema),reviewOutcome:Schema.optionalKey(reviewOutcomeSchema),
    diagnosticReviews:Schema.optionalKey(Schema.Array(Schema.StructWithRest(Schema.Struct({key:Schema.String,procedure:Schema.String,conclusion:Schema.String,evidenceRef:Schema.optionalKey(reviewEvidenceRefSchema)}),[Schema.Record(Schema.String,methodJsonSchema)]))),
    framing:Schema.StructWithRest(Schema.Struct({final_grade:grade,candidate_grade:grade,points:Schema.Finite,is_final:Schema.Boolean}),[Schema.Record(Schema.String,methodJsonSchema)]),
  }),[Schema.Record(Schema.String,methodJsonSchema)]),
}).check(Schema.makeFilter(review=>{
  const document=review.document;
  if(!document.requirementsRef&&!document.reviewRequirements&&!document.reviewOutcome)return undefined;
  const requirements=document.reviewRequirements;const reference=document.requirementsRef;const outcome=document.reviewOutcome;
  if(!requirements||!reference||!outcome||reference.requirementsHash!==requirements.requirementsHash||reference.contract.sha256!==requirements.contract.sha256||requirements.profile.profileHash!==document.profileHash)return 'Julgamento sem vínculo exato com os requisitos congelados.';
  if(outcome.status!=='accepted'&&(document.framing.final_grade!==null||document.framing.is_final))return 'Julgamento rejeitado ou pendente não possui grau final positivo.';
  for(const answer of document.diagnosticReviews??[]){
    const family=requirements.families.find(family=>family.key===answer.key);
    const evidence=family?.evidenceRefs.find(evidence=>evidence.id===answer.evidenceRef?.id&&evidence.sha256===answer.evidenceRef.sha256);
    if(!evidence||!evidence.allowedProcedures.some(value=>value===answer.procedure))return 'Conferência sem evidência exata ou com procedimento não admitido.';
  }
  return undefined;
}));
export type FramingEvidence=typeof runtimeFramingEvidenceSchema.Type;
export type FramingReview=typeof runtimeFramingReviewSchema.Type;
