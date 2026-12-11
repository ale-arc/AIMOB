import {Schema} from 'effect';

const uuid=Schema.String.check(Schema.isUUID());
const narrative=Schema.String.check(Schema.isMaxLength(12000));
const subjects=Schema.Array(uuid).pipe(Schema.mutable);
export const runtimeRequesterSchema=Schema.Struct({name:narrative,identification:narrative,contact:narrative});
export const runtimeStatementSchema=Schema.Struct({text:narrative,subjectIds:subjects,authorId:Schema.optionalKey(uuid),recordedAt:Schema.optionalKey(Schema.String)});
export const guideSections=['region','land','improvements','legislation','undocumented_improvements','value_affecting_studies','efficient_use'] as const;
export const valueOrigins=['inspection','document','requester','paradigm_hypothesis'] as const;
export const inspectionAccessModes=['exterior','common_areas','other_unit','provided_interior_description'] as const;
export const runtimeGuideEntrySchema=Schema.Struct({text:Schema.optionalKey(narrative),notApplicableReason:Schema.optionalKey(narrative)});
const guideEntry=Schema.optionalKey(runtimeGuideEntrySchema);
export const runtimeGuideSectionsSchema=Schema.Struct({region:guideEntry,land:guideEntry,improvements:guideEntry,legislation:guideEntry,
  undocumented_improvements:guideEntry,value_affecting_studies:guideEntry,efficient_use:guideEntry});
export const runtimeCharacterizationSchema=Schema.Struct({address:narrative,registration:narrative,documentaryDescription:narrative,physicalDescription:narrative,occupation:narrative,
  sections:Schema.optionalKey(runtimeGuideSectionsSchema),
  valueOrigins:Schema.optionalKey(Schema.Record(Schema.String,Schema.Literals(valueOrigins)))});
export const runtimeInspectionScopeSchema=Schema.Struct({kind:Schema.Literals(['full','partial']),access:Schema.optionalKey(Schema.Array(Schema.Literals(inspectionAccessModes)).pipe(Schema.mutable)),
  interiorJustification:Schema.optionalKey(narrative),alternativeSources:Schema.optionalKey(narrative)});
export const runtimeInspectorSchema=Schema.Struct({responsibleTechnician:Schema.Boolean,name:Schema.optionalKey(narrative),registration:Schema.optionalKey(narrative)});
const inspectionFields={responsible:narrative,reason:narrative,limitations:narrative,evidenceIds:Schema.Array(uuid).pipe(Schema.mutable)};
export const runtimeInspectionSchema=Schema.Union([
  Schema.Struct({...inspectionFields,status:Schema.Literal('performed'),performedAt:Schema.String,scope:Schema.optionalKey(runtimeInspectionScopeSchema),inspector:Schema.optionalKey(runtimeInspectorSchema)}),
  Schema.Struct({...inspectionFields,status:Schema.Literal('not_performed')}),
]);
export const runtimeParadigmSchema=Schema.Struct({kind:Schema.Literals(['hypothetical','virtual']),
  hypotheses:Schema.optionalKey(Schema.Array(Schema.Struct({variableKey:Schema.String,hypothesis:narrative})).pipe(Schema.mutable)),justification:narrative,
  agreement:Schema.optionalKey(Schema.Struct({party:narrative,agreedAt:Schema.String,terms:narrative,evidenceIds:Schema.optionalKey(Schema.Array(uuid).pipe(Schema.mutable))}))});
export const runtimeSubjectDossierSchema=Schema.Struct({
  characterization:runtimeCharacterizationSchema,inspection:Schema.optionalKey(runtimeInspectionSchema),paradigm:Schema.optionalKey(runtimeParadigmSchema),assumptions:narrative,limitations:narrative,
  authorId:Schema.optionalKey(uuid),recordedAt:Schema.optionalKey(Schema.String),
});
export const runtimeArtifactSchema=Schema.Struct({path:Schema.String,sha256:Schema.String.check(Schema.isPattern(/^[a-f0-9]{64}$/)),mediaType:Schema.Literals(['application/pdf','image/png','image/jpeg']),sizeBytes:Schema.Int});
export const runtimeEvidenceSchema=Schema.Struct({
  id:uuid,appraisalId:uuid,subjectIds:subjects,createdRevision:Schema.Int,
  originalName:Schema.String,origin:narrative,recordedAt:Schema.String,artifact:runtimeArtifactSchema,
});
export const runtimeScaleSchema=Schema.Struct({description:narrative,criteria:narrative,source:narrative,codes:Schema.Array(Schema.Struct({value:Schema.Finite,meaning:narrative})).pipe(Schema.mutable)});
export const runtimeInspectionPartiesSchema=Schema.Struct({recordedBy:Schema.String,inspectorIsResponsibleTechnician:Schema.NullOr(Schema.Boolean),inspector:Schema.NullOr(Schema.String)});
export const runtimeDossierProjectionSchema=Schema.Struct({subjectId:uuid,requester:Schema.NullOr(runtimeRequesterSchema),dossier:Schema.NullOr(runtimeSubjectDossierSchema),
  inspectionParties:Schema.optionalKey(Schema.NullOr(runtimeInspectionPartiesSchema)),
  marketDiagnosis:Schema.NullOr(Schema.String),sharedAssumptions:Schema.NullOr(Schema.String),sharedLimitations:Schema.NullOr(Schema.String),evidence:Schema.Array(runtimeEvidenceSchema).pipe(Schema.mutable),pending:Schema.Array(Schema.String).pipe(Schema.mutable)});
export type RuntimeEvidence=typeof runtimeEvidenceSchema.Type;
export type RuntimeSubjectDossier=typeof runtimeSubjectDossierSchema.Type;
export type RuntimeStatement=typeof runtimeStatementSchema.Type;
export type RuntimeInspection=typeof runtimeInspectionSchema.Type;
export type RuntimeParadigm=typeof runtimeParadigmSchema.Type;
export type RuntimeCharacterization=typeof runtimeCharacterizationSchema.Type;
export type GuideSection=typeof guideSections[number];
export type ValueOrigin=typeof valueOrigins[number];
export type InspectionAccessMode=typeof inspectionAccessModes[number];
