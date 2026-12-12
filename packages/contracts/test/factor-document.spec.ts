import {describe,expect,test} from 'bun:test';
import {Schema} from 'effect';
import current from '../../../apps/web/src/runtime/fixtures/factor-document-fa.json';
import {factorAdoptionDomainSchema,factorDocumentReadinessSchema,factorDocumentSchema} from '../src/factor-document.js';

const clone=<T>(value:T):T=>structuredClone(value);
const readiness=Schema.decodeUnknownSync(factorDocumentReadinessSchema);
const adoption=Schema.decodeUnknownSync(factorAdoptionDomainSchema);

describe('memória de fatores (F5)',()=>{
  test('decodifica a memória, a prontidão e o domínio de adoção reais',()=>{
    expect(Schema.decodeUnknownSync(factorDocumentSchema)(current.document).idempotencyKey).toBe('fixture');
    expect(readiness(current.readiness).publishable).toBe(false);
    const domain=adoption(current.adoption);
    expect(domain.state).toBe('eligible');
    expect(domain.adoptedValue).toBe(current.adoption.evidence.center.value);
    expect(domain.evaluationInterval?.inheritsCoverage).toBe(false);
  });
  test('recusa aprovação, prontidão incoerente ou adoção sem regime elegível',()=>{
    expect(()=>readiness({...clone(current.readiness),canApprove:true})).toThrow();
    const ready={...clone(current.readiness),state:current.readiness.state==='ready'?'blocked':'ready'};
    expect(()=>readiness(ready)).toThrow();
    const blocked={...clone(current.adoption),state:'blocked'};
    expect(()=>adoption(blocked)).toThrow();
    const valueless={...clone(current.adoption),adoptedValue:null};
    expect(()=>adoption(valueless)).toThrow();
    const covered=clone(current.adoption);covered.evaluationInterval.inheritsCoverage=true as never;
    expect(()=>adoption(covered)).toThrow();
    const probable={...clone(current.adoption),probabilityAssigned:true};
    expect(()=>adoption(probable)).toThrow();
  });
  test('limite ausente no domínio de adoção exige o motivo do motor',()=>{
    const absent=(reason:string|null)=>{
      const domain=clone(current.adoption);
      Object.assign(domain.evidence.candidateInterval,{state:'unavailable',lower:null,upper:null,reason});
      return domain;
    };
    expect(adoption(absent('Preços constantes.')).evidence.candidateInterval.reason).toBe('Preços constantes.');
    expect(()=>adoption(absent(null))).toThrow();
    const half=clone(current.adoption);half.evaluationInterval.profileBand.lower=null as never;
    expect(()=>adoption(half)).toThrow();
  });
  test('recusa campo fora do contrato',()=>{
    const extra={...clone(current.document),conclusion:'adopted'};
    expect(()=>Schema.decodeUnknownSync(factorDocumentSchema)(extra)).toThrow();
  });
});
