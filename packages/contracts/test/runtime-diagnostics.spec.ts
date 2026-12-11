import {describe,expect,it} from 'bun:test';
import {Schema} from 'effect';
import {DIAGNOSTICS_CONTRACT,HISTORICAL_DIAGNOSTICS_CONTRACT,diagnosticsContractSchema,diagnosticsResultError} from '../src/runtime-diagnostics.js';

const variance={details:{tests:{breusch_pagan:{variant:'studentized_koenker'},white:{method:'white_lm',classification:'conditional_mathematical',qualification:'not_established_by_calculation',execution_status:'skipped'}}}};
const dw={method:'durbin_watson_descriptive',p_value:null,classification:'descriptive',qualification:'not_established_by_calculation'};
const base={method:'breusch_godfrey_lm',lag:1,initial_fill:0};
const qualified={...base,classification:'inferential',qualification:'established_by_reference_campaign',execution_status:'completed',statistic:6.44,p_value:0.0112,significance_level:0.05,conditional_hypothesis_result:'rejected',inferential_execution_status:'completed'};
const candidate={...base,classification:'conditional_mathematical',qualification:'not_established_by_declaration',candidate_p_value:0.0112,p_value:null};
function result(contract:{version:string},bg:Record<string,unknown>,serial='admitted_scope'){
  return {diagnostics_contract:contract,observation_count:12,robust_inference:{estimators:{}},
    diagnostics:{homoscedasticity:variance,autocorrelation:{execution_status:'skipped',status:'manual',p_value:null,details:{serial_scope:{status:serial},tests:{durbin_watson:dw,breusch_godfrey:bg}}}}};
}
const joint={method:'wald_f',distribution:'F',classification:'conditional_mathematical',qualification:'not_established_by_calculation'};
const robust={estimators:Object.fromEntries(['HC0','HC1','HC2','HC3'].map(kind=>[kind,{jointTest:joint}]))};
const error=(value:ReturnType<typeof result>)=>diagnosticsResultError({...value,robust_inference:robust});

describe('Breusch-Godfrey under the diagnostics contracts',()=>{
  it('accepts both sealed contracts and nothing else',()=>{
    const decode=Schema.decodeUnknownSync(diagnosticsContractSchema);
    expect(decode(DIAGNOSTICS_CONTRACT)).toEqual(DIAGNOSTICS_CONTRACT);
    expect(decode(HISTORICAL_DIAGNOSTICS_CONTRACT)).toEqual(HISTORICAL_DIAGNOSTICS_CONTRACT);
    expect(()=>decode({version:'1.1.0',sha256:HISTORICAL_DIAGNOSTICS_CONTRACT.sha256})).toThrow();
  });
  it('1.1.0 publishes the p-value only in the admitted scope and decided against the serial alpha',()=>{
    expect(error(result(DIAGNOSTICS_CONTRACT,qualified))).toBeUndefined();
    expect(error(result(DIAGNOSTICS_CONTRACT,qualified,'out_of_scope'))).toBeDefined();
    expect(error(result(DIAGNOSTICS_CONTRACT,{...qualified,conditional_hypothesis_result:'not_rejected'}))).toBeDefined();
    expect(error(result(DIAGNOSTICS_CONTRACT,{...qualified,candidate_p_value:0.0112}))).toBeDefined();
    const skipped={...qualified,execution_status:'skipped',statistic:null,p_value:null,conditional_hypothesis_result:null,inferential_execution_status:'skipped',unavailable_reason:'A sequência serial tem espaçamento irregular.'};
    expect(error(result(DIAGNOSTICS_CONTRACT,skipped,'out_of_scope'))).toBeUndefined();
    expect(error(result(DIAGNOSTICS_CONTRACT,{...skipped,p_value:0.2},'out_of_scope'))).toBeDefined();
  });
  it('1.0.0 keeps the candidate and refuses a borrowed qualification',()=>{
    expect(error(result(HISTORICAL_DIAGNOSTICS_CONTRACT,candidate))).toBeUndefined();
    expect(error(result(HISTORICAL_DIAGNOSTICS_CONTRACT,qualified))).toBeDefined();
  });
});
