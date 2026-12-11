import {describe,expect,test} from 'bun:test';
import {Schema} from 'effect';
import current from '../../../apps/web/src/runtime/fixtures/factor-document-fa.json';
import {factorAdoptionDomainSchema,factorDocumentReadinessSchema,factorDocumentSchema} from '../src/factor-document.js';

const clone=<T>(value:T):T=>structuredClone(value);

describe('memória de fatores (F5)',()=>{
  test('decodifica a memória, a prontidão e o domínio de adoção reais',()=>{
    expect(Schema.decodeUnknownSync(factorDocumentSchema)(current.document).idempotencyKey).toBe('fixture');
    expect(Schema.decodeUnknownSync(factorDocumentReadinessSchema)(current.readiness).state).toBe('blocked');
    expect(Schema.decodeUnknownSync(factorAdoptionDomainSchema)(current.adoption).adoptedValue).toBeNull();
  });
  test('recusa conclusão, aprovação ou valor adotado',()=>{
    const approvable={...clone(current.readiness),canApprove:true};
    expect(()=>Schema.decodeUnknownSync(factorDocumentReadinessSchema)(approvable)).toThrow();
    const adopted={...clone(current.adoption),adoptedValue:123};
    expect(()=>Schema.decodeUnknownSync(factorAdoptionDomainSchema)(adopted)).toThrow();
    const eligible={...clone(current.adoption),eligible:true};
    expect(()=>Schema.decodeUnknownSync(factorAdoptionDomainSchema)(eligible)).toThrow();
  });
  test('recusa campo fora do contrato',()=>{
    const extra={...clone(current.document),conclusion:'adopted'};
    expect(()=>Schema.decodeUnknownSync(factorDocumentSchema)(extra)).toThrow();
  });
});
