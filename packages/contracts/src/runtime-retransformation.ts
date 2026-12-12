import {Schema} from 'effect';
const justification=Schema.String.check(Schema.makeFilter(value=>{const count=[...value].filter(character=>character.trim().length>0).length;return count>=10&&count<=4000?undefined:'Justifique o pressuposto entre 10 e 4000 caracteres.';}));
export const retransformationMethodSchema=Schema.Literals(['inverse_function','lognormal_mean','smearing']);
// Só a média lognormal supõe normalidade; o smearing de Duan declara apenas a variância constante.
export const retransformationAssumptionsSchema=Schema.Struct({normalErrorJustification:Schema.optionalKey(justification),constantVarianceJustification:justification});
type Declaration={readonly method:typeof retransformationMethodSchema.Type;readonly assumptions?:typeof retransformationAssumptionsSchema.Type};
function declarationError({method,assumptions}:Declaration):string|undefined{
  switch(method){
    case 'inverse_function':return assumptions?'Pressupostos da média lognormal não se aplicam à inversa simples.':undefined;
    case 'lognormal_mean':return assumptions?.normalErrorJustification===undefined?'Declare os pressupostos da média lognormal.':undefined;
    case 'smearing':
      if(!assumptions)return 'Justifique a variância constante dos erros para o smearing de Duan.';
      return assumptions.normalErrorJustification===undefined?undefined:'O smearing de Duan não supõe normalidade dos erros.';
  }
}
export const runtimeRetransformationSchema=Schema.Struct({method:retransformationMethodSchema,assumptions:Schema.optionalKey(retransformationAssumptionsSchema)}).check(Schema.makeFilter(declarationError));
export type RuntimeRetransformation=typeof runtimeRetransformationSchema.Type;
export const retransformationContractSchema=Schema.Struct({version:Schema.Literals(['1.0.0','1.1.0']),sha256:Schema.String.check(Schema.isPattern(/^[a-f0-9]{64}$/))});
export const retransformationPendingSchema=Schema.Struct({key:Schema.Literal('run.retransformation'),status:Schema.Literal('manual'),evidence:Schema.Array(Schema.String),reason:Schema.String});
export const retransformationDescriptionSchema=Schema.Struct({
  contract:retransformationContractSchema,method:retransformationMethodSchema,dependent_scale:Schema.String,
  estimand:Schema.String,formula:Schema.String,requires_professional_review:Schema.Boolean,limitations:Schema.Array(Schema.String),
  confidence_interval_label:Schema.String,prediction_interval_label:Schema.String,
  qualification_status:Schema.Literals(['conditional','requires_review']),qualification_reasons:Schema.Array(Schema.String),
  assumptions:Schema.optionalKey(retransformationAssumptionsSchema),variance_estimate:Schema.optionalKey(Schema.Finite),
  memory:Schema.Array(Schema.Struct({label:Schema.String,text:Schema.String})),inverse_branch:Schema.optionalKey(Schema.Literals(['positive','negative'])),
  pending:Schema.optionalKey(retransformationPendingSchema),
}).check(Schema.makeFilter(details=>details.contract.version==='1.0.0'&&(details.method==='smearing'||details.pending)?'O contrato de retransformação 1.0.0 não tem smearing nem pendência.':undefined));
const legacyDescriptionSchema=Schema.Struct({method:Schema.String,estimand:Schema.String,requires_professional_review:Schema.Boolean,limitations:Schema.String});
export const regressionRetransformationDetailsSchema=Schema.Union([retransformationDescriptionSchema,legacyDescriptionSchema]);
export type RetransformationDescription=typeof retransformationDescriptionSchema.Type;
