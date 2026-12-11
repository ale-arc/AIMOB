import {Schema} from 'effect';
const justification=Schema.String.check(Schema.makeFilter(value=>{const count=[...value].filter(character=>character.trim().length>0).length;return count>=10&&count<=4000?undefined:'Justifique o pressuposto entre 10 e 4000 caracteres.';}));
export const retransformationAssumptionsSchema=Schema.Struct({normalErrorJustification:justification,constantVarianceJustification:justification});
export const runtimeRetransformationSchema=Schema.Struct({method:Schema.Literals(['inverse_function','lognormal_mean']),assumptions:Schema.optionalKey(retransformationAssumptionsSchema)}).check(Schema.makeFilter(value=>value.method==='lognormal_mean'&&!value.assumptions?'Declare os pressupostos da média lognormal.':value.method==='inverse_function'&&value.assumptions?'Pressupostos da média lognormal não se aplicam à inversa simples.':undefined));
export type RuntimeRetransformation=typeof runtimeRetransformationSchema.Type;
export const retransformationContractSchema=Schema.Struct({version:Schema.Literal('1.0.0'),sha256:Schema.String.check(Schema.isPattern(/^[a-f0-9]{64}$/))});
export const retransformationDescriptionSchema=Schema.Struct({
  contract:retransformationContractSchema,method:Schema.Literals(['inverse_function','lognormal_mean']),dependent_scale:Schema.String,
  estimand:Schema.String,formula:Schema.String,requires_professional_review:Schema.Boolean,limitations:Schema.Array(Schema.String),
  confidence_interval_label:Schema.String,prediction_interval_label:Schema.String,
  qualification_status:Schema.Literals(['conditional','requires_review']),qualification_reasons:Schema.Array(Schema.String),
  assumptions:Schema.optionalKey(retransformationAssumptionsSchema),variance_estimate:Schema.optionalKey(Schema.Finite),
  memory:Schema.Array(Schema.Struct({label:Schema.String,text:Schema.String})),inverse_branch:Schema.optionalKey(Schema.Literals(['positive','negative'])),
});
const legacyDescriptionSchema=Schema.Struct({method:Schema.String,estimand:Schema.String,requires_professional_review:Schema.Boolean,limitations:Schema.String});
export const regressionRetransformationDetailsSchema=Schema.Union([retransformationDescriptionSchema,legacyDescriptionSchema]);
export type RetransformationDescription=typeof retransformationDescriptionSchema.Type;
