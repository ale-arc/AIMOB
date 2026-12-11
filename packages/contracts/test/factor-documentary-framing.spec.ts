import {describe,expect,it} from 'bun:test';
import {Schema} from 'effect';
import current from '../../../apps/web/src/runtime/fixtures/factor-documentary-framing-fa.json';
import {factorDocumentaryFramingSchema} from '../src/factor-documentary-framing.js';

const decode=Schema.decodeUnknownSync(factorDocumentaryFramingSchema);
const plan=()=>structuredClone(current) as Record<string,any>;

describe('Plano documental de fatores (F5)',()=>{
  it('decodifica o plano real sem perder campos',()=>{
    expect(JSON.parse(JSON.stringify(decode(current)))).toEqual(current);
  });
  it('itens profissionais não recebem classe nem pontos',()=>{
    for(const index of [0,2]){
      const forged=plan();Object.assign(forged.table3.items[index],{state:'computed_limited',candidateGrade:'III',points:3});
      expect(()=>decode(forged)).toThrow();
    }
  });
  it('total, grau efetivo e elegibilidades nunca são preenchidos',()=>{
    const total=plan();total.table4.totalPoints=10;expect(()=>decode(total)).toThrow();
    const graded=plan();graded.table4.finalGrade='II';expect(()=>decode(graded)).toThrow();
    for(const key of ['foundation','precision','pointAdoption','intervalAdoption','reportConclusion']){
      const forged=plan();forged.eligibility[key]=true;expect(()=>decode(forged)).toThrow();
    }
    const extra=plan();extra.adoptedValue=100;expect(()=>decode(extra)).toThrow();
  });
});
