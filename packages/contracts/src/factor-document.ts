import {Schema} from 'effect';
import {factorMeanIntervalCandidateSchema,factorMeanIntervalIntersectionSchema,factorMeanIntervalIntervalSchema} from './method-results.js';

/** Closed object: a field outside the published memory is refused, never ignored. */
function closed<const F extends Schema.Struct.Fields>(fields:F){
  return Schema.StructWithRest(Schema.Struct(fields),[Schema.Record(Schema.String,Schema.Unknown)]).check(Schema.makeFilter(value=>Object.keys(value).some(key=>!Object.hasOwn(fields,key))?'Campo fora da memória de fatores.':undefined));
}
const uuid=Schema.String.check(Schema.isPattern(/^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/));
const sha256=Schema.String.check(Schema.isPattern(/^[a-f0-9]{64}$/));
/** Evidence the core transcribes without the client reinterpreting it. */
const frozen=Schema.Record(Schema.String,Schema.Unknown);

/** Media type of the evidence memory: the same native DOCX of the report. */
export const factorDocumentMediaType='application/vnd.openxmlformats-officedocument.wordprocessingml.document' as const;

/** One immutable evidence memory (F5, factor-evidence:1.0.0 or 1.1.0) of a sealed IC80 execution. */
export const factorDocumentSchema=closed({
  id:uuid,appraisalId:uuid,executionId:uuid,subjectId:uuid,idempotencyKey:Schema.String,
  commandHash:sha256,assemblyHash:sha256,createdAt:Schema.String,
  artifact:closed({path:Schema.String,sha256,mediaType:Schema.Literal(factorDocumentMediaType),sizeBytes:Schema.Int}),
});
export type FactorDocument=typeof factorDocumentSchema.Type;

/** One readiness item; a missing item always carries its reason. */
export const factorDocumentCheckSchema=closed({key:Schema.String,label:Schema.String,satisfied:Schema.Boolean,reason:Schema.NullOr(Schema.String)});

/** Readiness of the memory (#47): ready once revision, foundation, precision and the responsible
 * decision are in place, with no independent review; the memory itself stays an evidence draft,
 * never submitted, approved or published. */
export const factorDocumentReadinessSchema=closed({
  version:Schema.Literal('1.1.0'),regime:Schema.Literal('factor-evidence-only'),state:Schema.Literals(['blocked','ready']),
  canSubmit:Schema.Literal(false),canApprove:Schema.Literal(false),publishable:Schema.Literal(false),
  scope:frozen,checks:Schema.Array(factorDocumentCheckSchema),decisionId:Schema.NullOr(uuid),
}).check(Schema.makeFilter(readiness=>(readiness.state==='ready')===readiness.checks.every(check=>check.satisfied)
  ||'A memória só fica pronta com todos os itens satisfeitos.'));
export type FactorDocumentReadiness=typeof factorDocumentReadinessSchema.Type;

/** A read-only question to the adoption domain of a sealed IC80 execution. */
export const factorAdoptionIntentSchema=closed({
  executionId:uuid,subjectId:uuid,objective:Schema.Literals(['market_value','price']),
  kind:Schema.Literals(['central','arbitrated']),intervalRequested:Schema.Boolean,
});
export type FactorAdoptionIntent=typeof factorAdoptionIntentSchema.Type;

/** What the domain transcribes of the IC80: a missing limit always carries the engine's reason. */
const adoptionEvidenceSchema=Schema.StructWithRest(Schema.Struct({
  candidateInterval:factorMeanIntervalCandidateSchema,profileBand:factorMeanIntervalIntervalSchema,intersection:factorMeanIntervalIntersectionSchema,
}),[frozen]);

/** Central adoption of a qualified IC80 (#47): the point is C with no resulting interval; a
 * requested interval evaluation publishes I and B apart and the admissible I∩B, which inherits no
 * coverage. Anything else stays blocked, with no value, interval or probability. */
export const factorAdoptionDomainSchema=closed({
  version:Schema.Literal('1.1.0'),regime:Schema.Literals(['factor-central-market-value','factor-central-evidence-only']),
  state:Schema.Literals(['eligible','blocked']),eligible:Schema.Boolean,
  intent:closed({objective:Schema.Literal('market_value'),kind:Schema.Literal('central'),intervalRequested:Schema.Boolean}),
  source:frozen,evidence:adoptionEvidenceSchema,scientificQualification:frozen,eligibility:frozen,
  probabilityAssigned:Schema.Literal(false),
  evaluationInterval:Schema.NullOr(closed({confidenceInterval:factorMeanIntervalCandidateSchema,profileBand:factorMeanIntervalIntervalSchema,admissible:factorMeanIntervalIntersectionSchema,inheritsCoverage:Schema.Literal(false)})),
  adoptedValue:Schema.NullOr(Schema.Number),
  reasons:Schema.Array(Schema.String),
}).check(Schema.makeFilter(domain=>{
  const eligible=domain.state==='eligible';
  if(domain.eligible!==eligible||(domain.regime==='factor-central-market-value')!==eligible||(domain.adoptedValue!==null)!==eligible)
    return 'Estado, regime e valor adotado do domínio de adoção precisam concordar.';
  if(domain.evaluationInterval!==null&&!(eligible&&domain.intent.intervalRequested))
    return 'A avaliação intervalar só existe com adoção elegível e intervalo pedido.';
  return undefined;
}));
export type FactorAdoptionDomain=typeof factorAdoptionDomainSchema.Type;
