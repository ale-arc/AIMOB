import { Schema } from 'effect';

const text=Schema.String.check(Schema.isPattern(/\S/));
const justification=text.check(Schema.makeFilter(value=>{const n=[...value.replace(/\s/g,'')].length;return n>=10&&n<=4000?undefined:'Fundamente a declaração com 10 a 4000 caracteres não brancos.';}));
const boundedText=(maximumBytes:number)=>text.check(Schema.makeFilter(value=>new TextEncoder().encode(value).length<=maximumBytes?undefined:`A proveniência excede ${maximumBytes} bytes UTF-8.`));
const hash=Schema.String.check(Schema.isPattern(/^[a-f0-9]{64}$/));

/** Identity of the sealed urban linear inference protocol consumed by the engine. */
export const inferenceContractSchema=Schema.Struct({version:Schema.Literal('1.0.0'),sha256:Schema.Literal('a008742781ead8f4554f7a37dbd18a238b1a39aab252a1c9925918392c84a16f')});
export const inferenceSelectionDeclarationSchema=Schema.Union([
  Schema.Struct({kind:Schema.Literal('unknown')}),
  Schema.Struct({kind:Schema.Literal('pre_specified'),justification,sourceReference:boundedText(4000)}),
  Schema.Struct({kind:Schema.Literal('same_sample_material_choice'),justification,criteria:Schema.Array(boundedText(1000)).check(Schema.makeFilter(items=>items.length>0&&items.length<=30?undefined:'Registre os critérios de seleção.'))}),
]);
export type InferenceSelectionDeclaration=typeof inferenceSelectionDeclarationSchema.Type;
export const inferenceSerialScopeSchema=Schema.Struct({
  // A declaração insuficiente é preservada; o motor publica o motivo de out_of_scope.
  sequence:Schema.String,orderingKey:Schema.String,positions:Schema.Record(Schema.String,Schema.Finite),containsLaggedDependent:Schema.Boolean,
  assumptions:Schema.optionalKey(Schema.Struct({normalErrorJustification:Schema.String,constantVarianceJustification:Schema.String,independentErrorJustification:Schema.String})),
});
export type InferenceSerialScope=typeof inferenceSerialScopeSchema.Type;
/** Professional declaration stored in the appraisal document. */
export const runtimeInferenceScopeSchema=Schema.Struct({selection:inferenceSelectionDeclarationSchema,serial:Schema.optionalKey(inferenceSerialScopeSchema)});
export type RuntimeInferenceScope=typeof runtimeInferenceScopeSchema.Type;

/** Evidence frozen in the regression result: never qualification by declaration. */
export const inferenceEvidenceSchema=Schema.Struct({
  contract:inferenceContractSchema,
  serial:Schema.Struct({status:Schema.Literals(['undeclared','admitted_scope','out_of_scope']),reason:Schema.NullOr(text),orderedElementIds:Schema.Array(text),spacing:Schema.NullOr(Schema.Finite),statisticalQualification:Schema.Literal('not_established_by_declaration'),declaredScope:Schema.NullOr(inferenceSerialScopeSchema)}),
  selection:Schema.Struct({provenance:Schema.Struct({declaration:inferenceSelectionDeclarationSchema,modelHash:hash,estimationSampleHash:hash,knownSameSampleSelection:Schema.Boolean}),preSpecifiedScope:Schema.Boolean,qualification:Schema.Literal('not_established_by_declaration'),reason:Schema.NullOr(text)}),
}).check(Schema.makeFilter(evidence=>{
  const {serial,selection}=evidence;
  if(serial.status==='admitted_scope'&&(serial.reason!==null||serial.spacing===null||serial.spacing<=0||!serial.declaredScope||serial.orderedElementIds.length<2))return 'Escopo serial admitido exige declaração, ordem e espaçamento positivo.';
  if(serial.status!=='admitted_scope'&&(serial.reason===null||serial.spacing!==null))return 'Escopo serial não admitido conserva o motivo e não publica espaçamento admitido.';
  if(serial.status==='undeclared'&&(serial.declaredScope!==null||serial.orderedElementIds.length!==0))return 'Sequência não declarada não recebe contexto inferido.';
  if(selection.preSpecifiedScope!==(selection.provenance.declaration.kind==='pre_specified')||(selection.preSpecifiedScope&&selection.provenance.knownSameSampleSelection))return 'Declaração prévia contradiz a proveniência da seleção.';
  return undefined;
}));
export type InferenceEvidence=typeof inferenceEvidenceSchema.Type;
/** Effective statistical policy published by the result; its seal is verified by the core on read. */
export const inferencePolicyDocumentSchema=Schema.StructWithRest(Schema.Struct({policyId:text,policyVersion:text,policyHash:hash,classification:text,label:text}),[Schema.Record(Schema.String,Schema.Unknown)]);
export type InferencePolicyDocument=typeof inferencePolicyDocumentSchema.Type;
