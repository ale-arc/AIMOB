import {describe,expect,it} from 'bun:test';
import {Schema} from 'effect';
import current from '../../../apps/web/src/runtime/fixtures/factor-sanitation-preview-fa.json';
import {factorSanitationPreviewSelection,factorsExecutionResultSchema,isFactorHomogenization,isFactorSanitationPreview} from '../src/method-results.js';

const decode=Schema.decodeUnknownSync(factorsExecutionResultSchema);
const wire=()=>structuredClone(current) as Record<string,any>;

describe('Prévia de Chauvenet (F3)',()=>{
  it('decodifica o wire real da prévia sem perder evidência',()=>{
    const result=decode(current);
    expect(isFactorSanitationPreview(result)).toBe(true);
    expect(isFactorHomogenization(result)).toBe(false);
    expect(JSON.parse(JSON.stringify(result))).toEqual(current);
    expect({contract:current.sanitation_preview_contract,criterion:current.criterion_ref}).toEqual(factorSanitationPreviewSelection);
  });
  it('nunca habilita atos, precisão ou adoção',()=>{
    for(const key of ['preview','acts','precision','adoption']){
      const forged=wire();forged.eligibility[key]=true;
      expect(()=>decode(forged)).toThrow();
    }
  });
  it('recusa trajetória que não encadeia do estado congelado',()=>{
    const reordered=wire();reordered.preview.finalIds=[...reordered.preview.finalIds].reverse();
    expect(()=>decode(reordered)).toThrow();
    const skipped=wire();skipped.preview.rounds[0].outputIds=skipped.preview.rounds[0].inputIds;
    expect(()=>decode(skipped)).toThrow();
    const otherCriterion=wire();otherCriterion.criterion_ref.criterionHash='0'.repeat(64);
    expect(()=>decode(otherCriterion)).toThrow();
  });
});
