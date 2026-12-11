import {describe,expect,it} from 'bun:test';
import {Schema} from 'effect';
import vectors from '../../../protocols/method-execution/runtime-0.1.0/result-conformance.json';
import {regressionMethodResultSchema} from '../src/method-results.js';
import {coherenceVerdictSchema,isVerdictCurrent,modelBehavior} from '../src/model-behavior.js';
const regression=()=>structuredClone(vectors.cases.find(case_=>case_.method==='regression')!.result);
const behavior={
  estimating_function:{dependent_scale:'Y = 1,00 + 2,00·X',transformed_scale:'Y = 1,00 + 2,00·X',dependent_transformation:'identity'},
  elasticity:{formula:'∂Y/∂X · X/Y',convention:'Elasticidade pontual.',points:[
    {point_kind:'sample_mean',subject_property_id:null,designation:null,values:{x:3},estimate:7,
      elasticities:{x:{value:0.857142,unavailable_reason:null},d:{value:null,unavailable_reason:'Variável dicotômica.'}}}]},
};
describe('Comportamento do modelo',()=>{
  it('lê a seção publicada e tolera resultados anteriores sem ela',()=>{
    const historical=Schema.decodeUnknownSync(regressionMethodResultSchema)(regression());
    expect(modelBehavior(historical)).toBeUndefined();
    const current=Schema.decodeUnknownSync(regressionMethodResultSchema)({...regression(),model_behavior:behavior});
    expect(modelBehavior(current)?.elasticity.points[0]?.elasticities['d']).toEqual({value:null,unavailable_reason:'Variável dicotômica.'});
  });
  it('vale o veredito só para o resultado que leu',()=>{
    const verdict=Schema.decodeUnknownSync(coherenceVerdictSchema)({variable:'x',verdict:'coherent',justification:'Cresce com a área.',executionId:'6a0c1c2e-0b7b-4a59-8f5e-3c9e2b8b7a11',resultHash:'a'.repeat(64)});
    expect(isVerdictCurrent(verdict,{method:'regression',resultHash:'a'.repeat(64)})).toBe(true);
    expect(isVerdictCurrent(verdict,{method:'regression',resultHash:'b'.repeat(64)})).toBe(false);
    expect(isVerdictCurrent(verdict,undefined)).toBe(false);
    expect(()=>Schema.decodeUnknownSync(coherenceVerdictSchema)({...verdict,verdict:'inferido'})).toThrow();
  });
});
