import {Schema} from 'effect';

/**
 * Versioned factor sources and canonical preparation (`urban-factor-sources@1.0.0`, F1).
 * The Rust core seals publications and derives the documentary assessment; the interface only
 * transports declarations and shows what was frozen. Scientific qualification is never granted.
 */
const sha256=Schema.String.check(Schema.makeFilter(value=>/^[0-9a-f]{64}$/.test(value)?undefined:'SHA-256 inválido.'));
export const factorSourcesContractSchema=Schema.Struct({version:Schema.Literal('1.0.0'),sha256});

export const factorInputFieldSchema=Schema.Union([
  Schema.Struct({kind:Schema.Literal('numeric'),unit:Schema.String,minimum:Schema.Finite,maximum:Schema.Finite}),
  Schema.Struct({kind:Schema.Literal('text'),values:Schema.Array(Schema.String).pipe(Schema.mutable)}),
]);
export const factorCharacteristicFieldSchema=Schema.Struct({
  key:Schema.String,minimum:Schema.Finite,maximum:Schema.Finite,inputField:Schema.NullOr(factorInputFieldSchema),
});
export const factorApplicationFieldSchema=Schema.Struct({
  characteristics:Schema.Array(factorCharacteristicFieldSchema).pipe(Schema.mutable),
  typologies:Schema.Array(Schema.String).pipe(Schema.mutable),regions:Schema.Array(Schema.String).pipe(Schema.mutable),
  validFrom:Schema.String,validUntil:Schema.String,
});
export const factorSourceEvidenceRefSchema=Schema.Struct({appraisalId:Schema.String,evidenceId:Schema.String});
export const factorSourceDocumentSchema=Schema.Struct({
  title:Schema.String,origin:Schema.Literals(['technical_entity','author_study']),authorEntity:Schema.String,
  methodology:Schema.String,sampling:Schema.String,calculations:Schema.String,
  composition:Schema.Literal('additive_with_separate_offer'),applicationField:factorApplicationFieldSchema,
  ascertainedAt:Schema.String,reviewedAt:Schema.String,conditions:Schema.String,limitations:Schema.String,
  evidenceRefs:Schema.Array(factorSourceEvidenceRefSchema).pipe(Schema.mutable),
});
export const factorSourceScopeSchema=Schema.Literals(['organization','case']);
export const factorSourceVersionSchema=Schema.Struct({
  sourceId:Schema.String,version:Schema.Int,scope:factorSourceScopeSchema,appraisalId:Schema.NullOr(Schema.String),
  document:factorSourceDocumentSchema,evidenceSnapshots:Schema.Array(Schema.Unknown),actorId:Schema.String,recordedAt:Schema.String,
  hash:sha256,
  application:Schema.Struct({state:Schema.Literals(['documented','pending']),reasons:Schema.Array(Schema.String)}),
  scientificQualification:Schema.Struct({status:Schema.Literal('not_established'),reasons:Schema.Array(Schema.String)}),
});
export const factorSourceWithdrawalSchema=Schema.Struct({
  id:Schema.String,sourceId:Schema.String,justification:Schema.String,actorId:Schema.String,recordedAt:Schema.String,hash:sha256,
});
export const factorSourceRecordSchema=Schema.Struct({
  id:Schema.String,scope:factorSourceScopeSchema,appraisalId:Schema.NullOr(Schema.String),createdAt:Schema.String,
  versions:Schema.Array(factorSourceVersionSchema),withdrawals:Schema.Array(factorSourceWithdrawalSchema),
});

export const factorSourceRefSchema=Schema.Struct({sourceId:Schema.String,version:Schema.Int,hash:sha256});
export const factorAssignmentSchema=Schema.Struct({
  elementId:Schema.String,
  offer:Schema.Struct({value:Schema.Finite,justification:Schema.String}),
  factors:Schema.Array(Schema.Struct({characteristicKey:Schema.String,value:Schema.Finite,sourceRef:factorSourceRefSchema})).pipe(Schema.mutable),
});
export const factorReferenceKindSchema=Schema.Literals(['appraised_property','paradigm_situation']);
/** Configuration stored in the case: prices and attributes come from the audited sample. */
export const factorPreparationSchema=Schema.Struct({
  subjectId:Schema.String,
  reference:Schema.Struct({kind:factorReferenceKindSchema,justification:Schema.String}),
  contextKeys:Schema.Struct({typologyKey:Schema.String,regionKey:Schema.String}),
  assignments:Schema.Array(factorAssignmentSchema).pipe(Schema.mutable),
});

export type FactorSourceDocument=typeof factorSourceDocumentSchema.Type;
export type FactorSourceVersion=typeof factorSourceVersionSchema.Type;
export type FactorSourceRecord=typeof factorSourceRecordSchema.Type;
export type FactorSourceWithdrawal=typeof factorSourceWithdrawalSchema.Type;
export type FactorAssignment=typeof factorAssignmentSchema.Type;
export type FactorPreparation=typeof factorPreparationSchema.Type;

/** Latest version still open to new use; a withdrawn source offers none. */
export function usableVersion(record:FactorSourceRecord):FactorSourceVersion|undefined{
  return record.withdrawals.length?undefined:record.versions[record.versions.length-1];
}
