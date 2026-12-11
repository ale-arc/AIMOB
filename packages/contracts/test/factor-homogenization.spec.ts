import {describe,expect,it} from 'bun:test';
import {Schema} from 'effect';
import current from '../../../apps/web/src/runtime/fixtures/factor-homogenization-fa.json';
import historical from '../../../crates/aimob-core/tests/fixtures/factor-historical-excluded-zero.json';
import {factorHomogenizationContract,factorsExecutionResultSchema,isFactorHomogenization,isFactorPreparation} from '../src/method-results.js';

const decode=Schema.decodeUnknownSync(factorsExecutionResultSchema);
const wire=()=>structuredClone(current) as Record<string,any>;

describe('Homogeneização limitada de fatores (F2)',()=>{
  it('decodifica o wire real do produtor corrente sem perder evidência',()=>{
    const result=decode(current);
    expect(isFactorHomogenization(result)).toBe(true);
    expect(isFactorPreparation(result)).toBe(false);
    expect(JSON.parse(JSON.stringify(result))).toEqual(current);
    expect(current.homogenization_contract).toEqual(factorHomogenizationContract);
  });
  it('conserva o registro histórico 2.1.0 e recusa identidades cruzadas',()=>{
    expect(isFactorHomogenization(decode(historical))).toBe(true);
    expect(()=>decode({...wire(),engine_version:'2.1.0'})).toThrow();
    expect(()=>decode({...historical,engine_version:'2.1.1'})).toThrow();
  });
  it('nunca publica elegibilidade de adoção nem compara conjuntos divergentes',()=>{
    const adoptable=wire();adoptable.eligibility.adoption=true;
    expect(()=>decode(adoptable)).toThrow();
    const changedSet=wire();changedSet.analysis.offerAdjusted={...changedSet.analysis.offerAdjusted,elementIds:['FA-A','FA-B'],count:2};
    expect(()=>decode(changedSet)).toThrow();
    const otherProfile=wire();otherProfile.normativeComponents.profile.profileVersion='2011.v4';
    expect(()=>decode(otherProfile)).toThrow();
  });
});
