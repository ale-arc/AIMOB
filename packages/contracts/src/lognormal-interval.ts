import {Schema} from 'effect';
const text=Schema.String.check(Schema.isPattern(/\S/));
export const lognormalIntervalContractSchema=Schema.Struct({version:Schema.Literal('1.0.0'),sha256:Schema.Literal('5e2f16ef654e73fae5b199dfdf1b018dc83c047bbc702bc5444c42be901ed3f3')});
const bounds=Schema.Struct({low:Schema.Finite,high:Schema.Finite}).check(Schema.makeFilter(pair=>pair.low<=pair.high?undefined:'Limites lognormais invertidos.'));
export const lognormalIntervalEvidenceSchema=Schema.Struct({
  contract:lognormalIntervalContractSchema,family:Schema.Literal('lognormal_mean_joint_conservative'),target:Schema.Literal('original_conditional_arithmetic_mean'),
  nominal_confidence_level:Schema.Literal(0.8),marginal_confidence_level:Schema.Literal(0.9),coverage_lower_bound:Schema.Literal(0.8),alpha_eta:Schema.Literal(0.1),alpha_variance:Schema.Literal(0.1),
  coverage_statement:text,assumptions:Schema.Array(text).check(Schema.makeFilter(items=>items.length===3?undefined:'Hipóteses da família ausentes.')),sources:Schema.Array(text).check(Schema.makeFilter(items=>items.length>0?undefined:'Família sem fonte versionada.')),mathematical_status:Schema.Literals(['completed','unavailable']),bounds:Schema.NullOr(bounds),unavailable_reason:Schema.NullOr(text),
  inputs:Schema.Struct({eta_ln:Schema.Finite,residual_variance_ln:Schema.Finite,design_variance:Schema.Finite,degrees_of_freedom:Schema.Finite,source_log_base:Schema.Literals(['log','log10'])}),
  quantiles:Schema.NullOr(Schema.Struct({student_t_95:Schema.Finite.check(Schema.isGreaterThan(0)),chi_squared_05:Schema.Finite.check(Schema.isGreaterThan(0)),chi_squared_95:Schema.Finite.check(Schema.isGreaterThan(0))})),
  eta_interval:Schema.NullOr(bounds),variance_interval:Schema.NullOr(bounds),
  eligibility:Schema.Struct({precision:Schema.Literal(false),adoption:Schema.Literal(false),status:Schema.Literal('complementary_not_qualified'),reasons:Schema.Array(text).check(Schema.makeFilter(items=>items.length>0?undefined:'Bloqueio de elegibilidade sem motivo.'))}),
  memory:Schema.Array(Schema.Struct({label:text,text})),
}).check(Schema.makeFilter(value=>{
  if(value.mathematical_status==='unavailable')return value.bounds===null&&value.unavailable_reason?undefined:'Indisponibilidade matemática exige motivo e ausência de limites.';
  return value.bounds&&value.bounds.low>0&&value.bounds.high>=value.bounds.low&&value.quantiles&&value.eta_interval&&value.variance_interval&&value.unavailable_reason===null&&value.inputs.residual_variance_ln>0&&value.inputs.design_variance>=0&&value.inputs.degrees_of_freedom>0?undefined:'Região calculada exige parâmetros, quantis e limites positivos válidos.';
}));
export type LognormalIntervalEvidence=typeof lognormalIntervalEvidenceSchema.Type;
