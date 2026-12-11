import {describe,expect,it} from 'bun:test';
import {Schema} from 'effect';
import current from '../../../apps/web/src/runtime/fixtures/factor-mean-interval-fa.json';
import {factorMeanIntervalSelection,factorsExecutionResultSchema,isFactorMeanInterval,isFactorSanitationPreview} from '../src/method-results.js';

const decode=Schema.decodeUnknownSync(factorsExecutionResultSchema);
const wire=()=>structuredClone(current) as Record<string,any>;

describe('IC80 candidato da média (F5)',()=>{
  it('decodifica o wire real sem perder evidência',()=>{
    const result=decode(current);
    expect(isFactorMeanInterval(result)).toBe(true);
    expect(isFactorSanitationPreview(result)).toBe(false);
    expect(JSON.parse(JSON.stringify(result))).toEqual(current);
    expect({contract:current.mean_interval_contract,familyRef:current.family_ref}).toEqual(factorMeanIntervalSelection);
  });
  it('nunca habilita precisão, adoção ou conclusão do laudo',()=>{
    for(const key of ['precision','pointAdoption','intervalAdoption','reportConclusion']){
      const forged=wire();forged.eligibility[key]=true;
      expect(()=>decode(forged)).toThrow();
    }
    const graded=wire();graded.meanInterval.precision.qualifiedGrade='III';
    expect(()=>decode(graded)).toThrow();
    const covered=wire();covered.meanInterval.intersection.inheritsCoverage=true;
    expect(()=>decode(covered)).toThrow();
  });
  it('recusa limite imputado em componente indisponível e escopo de outra amostra',()=>{
    const imputed=wire();Object.assign(imputed.meanInterval.profileBand,{state:'unavailable',reason:'Indisponível.'});
    expect(()=>decode(imputed)).toThrow();
    const other=wire();other.scope.currentHead.canonicalSampleHash='0'.repeat(64);
    expect(()=>decode(other)).toThrow();
  });
});
