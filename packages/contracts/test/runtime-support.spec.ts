import {describe,expect,it} from 'bun:test';
import {Schema} from 'effect';
import vectors from '../../../protocols/method-execution/runtime-0.1.0/result-conformance.json';
import fixture from '../../../test/fixtures/multivariate-support.json';
import {regressionMethodResultSchema} from '../src/method-results.js';
import {subjectSupport,subjectSupportSchema,supportNoteSchema} from '../src/runtime-support.js';

const regression=()=>structuredClone(vectors.cases.find(case_=>case_.method==='regression')!.result) as Record<string,unknown>;
const withSupport=(support:unknown)=>{
  const base=regression();
  const projection={...(base['projections'] as Record<string,unknown>[]|undefined)?.[0],subject_property_id:'s0',point_estimate:10,
    confidence_interval:{low:9,high:11},support};
  return Schema.decodeUnknownSync(regressionMethodResultSchema)({...base,projections:[projection]});
};

describe('Suporte multivariado do avaliando',()=>{
  it('decodifica a saída real do motor com estados próprios por bloco',()=>{
    const [missing,observed,triangle]=fixture.supports.map(item=>Schema.decodeUnknownSync(subjectSupportSchema)(item));
    expect(missing!.coverage.combination?.status).toBe('not_observed');
    expect(missing!.hull.status).toBe('unavailable');
    expect(missing!.hull.reason_code).toBe('empty_stratum');
    expect(missing!.leverage.status).toBe('computed');
    expect(observed!.hull.partial_scope).toBe(true);
    expect(triangle!.hull.membership).toBe('exterior');
    expect(triangle!.ranges.variables.every(range=>range.inside)).toBe(true);
  });
  it('preserva a ausência em execução histórica e não transforma forma estranha em suporte',()=>{
    const historical=Schema.decodeUnknownSync(regressionMethodResultSchema)(regression());
    expect(subjectSupport(historical,'s0')).toEqual({kind:'absent'});
    expect(subjectSupport(withSupport(fixture.supports[0]),'s0').kind).toBe('available');
    expect(subjectSupport(withSupport({status:'unavailable',reason:'Hash divergente.'}),'s0'))
      .toEqual({kind:'unavailable',reason:'Hash divergente.'});
    const hull:Record<string,unknown>={...fixture.supports[2]!.hull};
    delete hull['margin'];
    const forged={...fixture.supports[2],hull};
    expect(subjectSupport(withSupport(forged),'s0').kind).toBe('unavailable');
  });
  it('recusa bloco indisponível sem motivo',()=>{
    const silent={...fixture.supports[0],neighbors:{status:'unavailable'}};
    expect(()=>Schema.decodeUnknownSync(subjectSupportSchema)(silent)).toThrow();
  });
  it('valida a anotação profissional ancorada',()=>{
    const note={subjectId:'6a0c1c2e-0b7b-4a59-8f5e-3c9e2b8b7a11',block:'hull',note:'Recomendo nova coleta.',
      executionId:'6a0c1c2e-0b7b-4a59-8f5e-3c9e2b8b7a12',resultHash:'a'.repeat(64),supportHash:'b'.repeat(64)};
    expect(Schema.decodeUnknownSync(supportNoteSchema)(note)).toEqual(note);
    expect(()=>Schema.decodeUnknownSync(supportNoteSchema)({...note,block:'risco'})).toThrow();
  });
});
