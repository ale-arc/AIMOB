import {describe,expect,it} from 'bun:test';
import {Schema} from 'effect';
import historical from '../../../apps/web/src/runtime/fixtures/factor-mean-interval-fa-1.0.0.json';
import current from '../../../apps/web/src/runtime/fixtures/factor-mean-interval-fa.json';
import {factorMeanIntervalSelection,factorsExecutionResultSchema,isFactorMeanInterval,isFactorSanitationPreview} from '../src/method-results.js';

const decode=Schema.decodeUnknownSync(factorsExecutionResultSchema);
const wire=()=>structuredClone(current) as Record<string,any>;
const prior=()=>structuredClone(historical) as Record<string,any>;

describe('IC80 da média (F5)',()=>{
  it('decodifica o wire qualificado real sem perder evidência',()=>{
    const result=decode(current);
    expect(isFactorMeanInterval(result)).toBe(true);
    expect(isFactorSanitationPreview(result)).toBe(false);
    expect(JSON.parse(JSON.stringify(result))).toEqual(current);
    expect({contract:current.mean_interval_contract,familyRef:current.family_ref}).toEqual(factorMeanIntervalSelection);
    expect(current.eligibility.reportConclusion).toBe(true);
  });
  it('lê o resultado 1.0.0 como anterior, sem promovê-lo',()=>{
    expect(JSON.parse(JSON.stringify(decode(historical)))).toEqual(historical);
    for(const key of ['precision','pointAdoption','intervalAdoption','reportConclusion']){
      const forged=prior();forged.eligibility[key]=true;
      expect(()=>decode(forged)).toThrow();
    }
    const promoted=prior();promoted.scientificQualification.status='qualified_in_scope';
    expect(()=>decode(promoted)).toThrow();
    const graded=prior();graded.meanInterval.precision.qualifiedGrade='III';
    expect(()=>decode(graded)).toThrow();
  });
  it('abre precisão, adoção e conclusão juntas, com a classe de I',()=>{
    for(const key of ['precision','pointAdoption','intervalAdoption','reportConclusion']){
      const partial=wire();partial.eligibility[key]=false;
      expect(()=>decode(partial)).toThrow();
    }
    const regraded=wire();regraded.meanInterval.precision.qualifiedGrade=regraded.meanInterval.precision.candidateGrade==='I'?'II':'I';
    expect(()=>decode(regraded)).toThrow();
    const mixed=wire();mixed.engine_version='4.0.0';
    expect(()=>decode(mixed)).toThrow();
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
