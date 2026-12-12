import {describe,expect,it} from 'bun:test';
import {Schema} from 'effect';
import vectors from '../../../protocols/method-execution/runtime-0.1.0/result-conformance.json';
import {regressionMethodResultSchema} from '../src/method-results.js';
import {numericAvailabilitySchema,numericUnavailableReason} from '../src/numeric-availability.js';

/** O que o motor publica sem variância residual (`crates/aimob-engine/src/linear/regression.rs`). */
const published={execution_status:'completed',unavailable_reason:'Variância residual nula ou abaixo da resolução numérica.',fields:['f_statistic','model_p_value','p_values','studentized_residuals','confidence_intervals']};
const decode=Schema.decodeUnknownSync(numericAvailabilitySchema,{onExcessProperty:'error'});

describe('numeric_availability',()=>{
  it('decodifica o diagnóstico do motor e responde pelo campo listado',()=>{
    const result={diagnostics:{numeric_availability:decode({...published,fields:['model_p_value']})}};
    expect(numericUnavailableReason(result,'model_p_value')).toBe(published.unavailable_reason);
    expect(numericUnavailableReason(result,'f_statistic')).toBeNull();
    expect(numericUnavailableReason({diagnostics:{}},'model_p_value')).toBeNull();
    expect(decode(published).fields).toHaveLength(5);
  });
  it('recusa motivo vazio, lista vazia e campo desconhecido',()=>{
    expect(()=>decode({...published,unavailable_reason:' '})).toThrow();
    expect(()=>decode({...published,fields:[]})).toThrow();
    expect(()=>decode({...published,fields:['r_squared']})).toThrow();
    expect(()=>decode({...published,reason:'outro'})).toThrow();
  });
  it('é conferido no resultado da regressão',()=>{
    const {result}=vectors.cases.find(case_=>case_.method==='regression')!;
    const regression=(numeric_availability:unknown)=>Schema.decodeUnknownSync(regressionMethodResultSchema)({...result,diagnostics:{...result.diagnostics,numeric_availability}});
    expect(numericUnavailableReason(regression(published),'model_p_value')).toBe(published.unavailable_reason);
    expect(()=>regression({...published,unavailable_reason:null})).toThrow();
  });
});
