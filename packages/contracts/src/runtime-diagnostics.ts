import {Schema} from 'effect';

export const diagnosticsContractSchema=Schema.Struct({version:Schema.Literal('1.0.0'),sha256:Schema.Literal('cbc7b635a69b6c6c7aa6c8d391e9e776017316e7f6fbfb26286b4c1eaeae43cb')});

function record(value:unknown):value is Record<string,unknown>{return value!==null&&typeof value==='object'&&!Array.isArray(value);}
function field(value:unknown,...path:string[]):unknown{
  for(const key of path){if(!record(value))return undefined;value=value[key];}
  return value;
}
export function diagnosticsResultError(result:{diagnostics:unknown;robust_inference?:unknown;observation_count:number}):string|undefined{
  const auto=field(result.diagnostics,'autocorrelation');
  const dw=field(auto,'details','tests','durbin_watson');
  const bg=field(auto,'details','tests','breusch_godfrey');
  if(field(auto,'execution_status')!=='skipped'||field(auto,'status')!=='manual'||field(auto,'p_value')!==null||field(dw,'method')!=='durbin_watson_descriptive'||field(dw,'p_value')!==null||field(dw,'classification')!=='descriptive'||field(dw,'qualification')!=='not_established_by_calculation'||field(bg,'method')!=='breusch_godfrey_lm'||field(bg,'lag')!==1||field(bg,'initial_fill')!==0||field(bg,'p_value')!==null||field(bg,'classification')!=='conditional_mathematical'||field(bg,'qualification')!=='not_established_by_declaration')return 'Matemática serial candidata não pode ser promovida a inferência qualificada.';
  const tests=field(result.diagnostics,'homoscedasticity','details','tests');
  const white=field(tests,'white');
  if(field(tests,'breusch_pagan','variant')!=='studentized_koenker'||field(white,'method')!=='white_lm'||field(white,'classification')!=='conditional_mathematical'||field(white,'qualification')!=='not_established_by_calculation')return 'Variantes ou qualificação dos diagnósticos de variância divergentes.';
  if(field(white,'execution_status')==='completed'){
    const rank=field(white,'auxiliary_rank');
    if(typeof rank!=='number'||!Number.isInteger(rank)||rank<=1||rank>=result.observation_count||field(white,'degrees_of_freedom')!==rank-1||field(white,'auxiliary_residual_df')!==result.observation_count-rank)return 'White exige posto e graus de liberdade efetivos.';
  }
  for(const kind of ['HC0','HC1','HC2','HC3']){
    const joint=field(result.robust_inference,'estimators',kind,'jointTest');
    if(field(joint,'method')!=='wald_f'||field(joint,'distribution')!=='F'||field(joint,'classification')!=='conditional_mathematical'||field(joint,'qualification')!=='not_established_by_calculation')return 'Leitura global robusta sem protocolo ou com qualificação indevida.';
  }
}

export function diagnosticsMarkersPresent(result:{diagnostics:unknown;robust_inference?:unknown}):boolean{
  const estimators=field(result.robust_inference,'estimators');
  return (record(estimators)&&Object.values(estimators).some(estimator=>record(estimator)&&'jointTest' in estimator))
    ||field(result.diagnostics,'homoscedasticity','details','tests','white')!==undefined
    ||field(result.diagnostics,'autocorrelation','details','tests','breusch_godfrey')!==undefined
    ||field(result.diagnostics,'autocorrelation','details','tests','durbin_watson','method')==='durbin_watson_descriptive';
}
