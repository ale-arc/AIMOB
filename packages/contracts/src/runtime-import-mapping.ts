import {Schema} from 'effect';

/** Destino de uma coluna da planilha; a versão 2 do mapeamento tem um por coluna. */
export const runtimeImportTargetSchema = Schema.Union([
  Schema.Struct({kind:Schema.Literal('variable'),key:Schema.String}),
  Schema.Struct({kind:Schema.Literals(['id','state','justification','ignore'])}),
  Schema.Struct({kind:Schema.Literal('metadata'),field:Schema.Literals(['source','collectedAt','dataNature','address'])}),
]);
export const runtimeColumnMappingSchema = Schema.Struct({
  column:Schema.String,target:runtimeImportTargetSchema,unit:Schema.optionalKey(Schema.String),
});
export const runtimeStateEncodingSchema = Schema.Literals(['canonical','asterisk']);
export const runtimeImportMappingSchema = Schema.Struct({
  version:Schema.optionalKey(Schema.Literals([1,2])),
  idColumn:Schema.String,
  stateColumn:Schema.NullOr(Schema.String),
  justificationColumn:Schema.NullOr(Schema.String),
  stateEncoding:runtimeStateEncodingSchema,
  columns:Schema.optionalKey(Schema.Array(runtimeColumnMappingSchema)),
});
/** Arquivo, hash SHA-256 e aba de origem da tabela importada. */
export const runtimeImportSourceSchema = Schema.Struct({
  fileName:Schema.String,fileSha256:Schema.String,sheet:Schema.optionalKey(Schema.String),
});
/** Proveniência gravada no documento a cada importação confirmada. */
export const runtimeSampleImportRecordSchema = Schema.Struct({
  proposalHash:Schema.String,mode:Schema.Literals(['merge','replace']),
  mapping:runtimeImportMappingSchema,source:Schema.optionalKey(runtimeImportSourceSchema),
});
export type RuntimeImportTarget=typeof runtimeImportTargetSchema.Type;
export type RuntimeColumnMapping=typeof runtimeColumnMappingSchema.Type;
export type RuntimeSampleImportRecord=typeof runtimeSampleImportRecordSchema.Type;
