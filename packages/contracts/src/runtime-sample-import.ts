import {Schema} from 'effect';
import {runtimeComparableSchema} from './runtime.js';
import {
  runtimeColumnMappingSchema,runtimeImportMappingSchema,runtimeImportSourceSchema,runtimeStateEncodingSchema,
} from './runtime-import-mapping.js';

export const runtimeSampleImportInputSchema = Schema.Struct({
  csv:Schema.String,
  mode:Schema.Literals(['merge','replace']),
  mapping:runtimeImportMappingSchema,
  source:Schema.optionalKey(runtimeImportSourceSchema),
});
export const runtimeSampleImportDecisionSchema = Schema.Struct({
  id:Schema.String,
  choice:Schema.optionalKey(Schema.Literals(['local','incoming'])),
  duplicate:Schema.optionalKey(Schema.Literals(['keep','discard'])),
  justification:Schema.String,
});
const countsSchema = Schema.Struct({preserved:Schema.Int,active:Schema.Int,excluded:Schema.Int,unresolved:Schema.Int});
export const runtimeSampleImportPreviewSchema = Schema.Struct({
  canConfirm:Schema.Boolean,blockingIssues:Schema.Array(Schema.String),
  hash:Schema.String,before:countsSchema,after:countsSchema,
  rows:Schema.Array(Schema.Struct({
    line:Schema.Int,incoming:runtimeComparableSchema,current:Schema.NullOr(runtimeComparableSchema),
    incomingState:Schema.NullOr(Schema.Boolean),conflict:Schema.Boolean,
    missingOriginalReason:Schema.Boolean,issue:Schema.NullOr(Schema.String),
    duplicateOf:Schema.optionalKey(Schema.NullOr(Schema.String)),
  })),
  newIds:Schema.Array(Schema.String),changedIds:Schema.Array(Schema.String),removedIds:Schema.Array(Schema.String),
  missingOriginalReasonIds:Schema.Array(Schema.String),
});
/** Abas lidas de um XLSX (na interface) ou de um `.xls` (no núcleo), com a mesma estrutura. */
export const runtimeWorkbookSchema = Schema.Struct({
  sheets:Schema.Array(Schema.Struct({name:Schema.String,rows:Schema.Array(Schema.Array(Schema.String))})),
});
/** Mapeamento memorizado localmente, identificado pela assinatura dos cabeçalhos. */
export const runtimeImportMappingProfileSchema = Schema.Struct({
  signature:Schema.String,headers:Schema.Array(Schema.String),
  columns:Schema.Array(runtimeColumnMappingSchema),stateEncoding:runtimeStateEncodingSchema,updatedAt:Schema.String,
});
export type RuntimeSampleImportInput=typeof runtimeSampleImportInputSchema.Type;
export type RuntimeSampleImportDecision=typeof runtimeSampleImportDecisionSchema.Type;
export type RuntimeSampleImportPreview=typeof runtimeSampleImportPreviewSchema.Type;
export type RuntimeWorkbook=typeof runtimeWorkbookSchema.Type;
export type RuntimeImportMappingProfile=typeof runtimeImportMappingProfileSchema.Type;
