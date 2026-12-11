import {describe,expect,it} from 'bun:test';
import {Schema} from 'effect';
import current from '../../../apps/web/src/runtime/fixtures/factor-value-conversion-fa.json';
import {factorValueConversionSchema} from '../src/factor-value-conversion.js';

const decode=Schema.decodeUnknownSync(factorValueConversionSchema);
const conversion=()=>structuredClone(current) as Record<string,any>;

describe('Conversão de magnitude de fatores (F5)',()=>{
  it('decodifica a conversão real sem perder campos',()=>{
    expect(JSON.parse(JSON.stringify(decode(current)))).toEqual(current);
  });
  it('nunca herda cobertura, habilita adoção ou passa ao avaliando',()=>{
    const covered=conversion();covered.inheritsCoverage=true;expect(()=>decode(covered)).toThrow();
    const passed=conversion();passed.target.passageToAppraisedProperty='performed';expect(()=>decode(passed)).toThrow();
    for(const key of ['precision','pointAdoption','intervalAdoption','reportConclusion']){
      const forged=conversion();forged.eligibility[key]=true;expect(()=>decode(forged)).toThrow();
    }
  });
  it('recusa operação incoerente, base não positiva e limite imputado',()=>{
    const operation=conversion();operation.operation='divide_by_base';expect(()=>decode(operation)).toThrow();
    const base=conversion();base.base.value=0;expect(()=>decode(base)).toThrow();
    const imputed=conversion();Object.assign(imputed.converted.profileBand,{state:'unavailable',reason:'Indisponível.'});
    expect(()=>decode(imputed)).toThrow();
  });
});
