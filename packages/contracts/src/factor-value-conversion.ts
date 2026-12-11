import {Schema} from 'effect';
import {factorDocumentaryFramingSourceSchema} from './factor-documentary-framing.js';
import {factorMeanIntervalIntervalSchema,factorMeanIntervalNumberSchema} from './method-results.js';

/** Closed object: a field outside the published conversion is refused, never ignored. */
function closed<const F extends Schema.Struct.Fields>(fields:F){
  return Schema.StructWithRest(Schema.Struct(fields),[Schema.Record(Schema.String,Schema.Unknown)]).check(Schema.makeFilter(value=>Object.keys(value).some(key=>!Object.hasOwn(fields,key))?'Campo fora da conversão de magnitude de fatores.':undefined));
}
/** Current conversion contract and procedure (urban-factor-value-conversion 1.0.0). */
export const factorValueConversionContract={version:'1.0.0',sha256:'64bee362d901b037eed547eaceddb60ce4df71ddd0c1f46aae62c4cd3293ff52'} as const;
export const factorValueConversionRef={conversionId:'frozen-reference-unit-total-candidate',conversionVersion:'1.0.0',conversionHash:'7af2a8346aa39333200135bc9a3aad458e41af5bf7f22b1700b882412356ad60'} as const;
const magnitude=closed({category:Schema.Literals(['unit','total']),unit:Schema.String});
const components=closed({center:factorMeanIntervalNumberSchema,halfWidth:factorMeanIntervalNumberSchema,
  candidateInterval:factorMeanIntervalIntervalSchema,profileBand:factorMeanIntervalIntervalSchema,intersection:factorMeanIntervalIntervalSchema});
/** Candidate magnitudes in the same frozen reference: never coverage, precision or adoption. */
export const factorValueConversionSchema=closed({
  contract:closed({version:Schema.Literal(factorValueConversionContract.version),sha256:Schema.Literal(factorValueConversionContract.sha256)}),
  conversionRef:closed({conversionId:Schema.Literal(factorValueConversionRef.conversionId),conversionVersion:Schema.Literal(factorValueConversionRef.conversionVersion),conversionHash:Schema.Literal(factorValueConversionRef.conversionHash)}),
  classification:Schema.Literal('limited_reference_value_conversion'),state:Schema.Literals(['computed_limited','partial','unavailable']),
  source:factorDocumentaryFramingSourceSchema,
  target:closed({state:Schema.Literal('same_frozen_reference'),reference:Schema.Record(Schema.String,Schema.Unknown),
    correspondence:Schema.Literals(['declared_same_property','unqualified_paradigm']),passageToAppraisedProperty:Schema.Literal('not_performed')}),
  originalMagnitude:magnitude,complementaryMagnitude:magnitude,
  base:closed({key:Schema.String,label:Schema.String,unit:Schema.String,value:Schema.Finite.check(Schema.isGreaterThan(0)),source:Schema.String}),
  operation:Schema.Literals(['multiply_by_base','divide_by_base']),original:components,converted:components,
  originalRelativeWidthPercent:factorMeanIntervalNumberSchema,widthSource:Schema.Literal('original_candidate_interval'),inheritsCoverage:Schema.Literal(false),
  scientificQualification:Schema.StructWithRest(Schema.Struct({status:Schema.Literals(['not_established','qualified_in_scope']),reasons:Schema.Array(Schema.String).check(Schema.isMinLength(1))}),[Schema.Record(Schema.String,Schema.Unknown)]),
  eligibility:closed({precision:Schema.Literal(false),pointAdoption:Schema.Literal(false),intervalAdoption:Schema.Literal(false),reportConclusion:Schema.Literal(false)}),
  limitations:Schema.Array(Schema.String).check(Schema.isMinLength(1)),
}).check(Schema.makeFilter(value=>{
  const expected=value.originalMagnitude.category==='unit'?['total','multiply_by_base']:['unit','divide_by_base'];
  return value.complementaryMagnitude.category!==expected[0]||value.operation!==expected[1]?'Operação não corresponde às magnitudes publicadas.':undefined;
}));
export type FactorValueConversion=typeof factorValueConversionSchema.Type;
