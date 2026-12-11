import {describe,expect,it} from 'bun:test';
import {Schema} from 'effect';
import outcome from '../../../apps/web/src/runtime/fixtures/factor-sample-judgment-outcome.json';
import {factorSampleJudgmentCommandSchema,factorSampleJudgmentOutcomeSchema,factorSampleJudgmentsContract,hasIndividualReason} from '../src/factor-sample-judgments.js';

const command=()=>structuredClone(outcome.receipt.document.command) as Record<string,any>;
const decodeCommand=Schema.decodeUnknownSync(factorSampleJudgmentCommandSchema);

describe('Atos individuais da amostra (F4)',()=>{
  it('decodifica o resultado real do núcleo e o comando que ele selou',()=>{
    const decoded=Schema.decodeUnknownSync(factorSampleJudgmentOutcomeSchema)(outcome);
    expect(decoded.acts[0]?.document.action).toBe('exclude');
    expect(decoded.receipt.document.cursorState).toBe('open');
    expect(JSON.parse(JSON.stringify(decodeCommand(command())))).toEqual(command());
    expect(command().contract).toEqual(factorSampleJudgmentsContract);
  });
  it('recusa campo fora do contrato, critério qualificado e motivo curto',()=>{
    const extra=command();extra.qualified=true;
    expect(()=>decodeCommand(extra)).toThrow();
    const qualified=command();qualified.decisions[0].basis={kind:'qualified_criterion',qualificationRef:{id:crypto.randomUUID(),hash:'a'.repeat(64)}};
    expect(()=>decodeCommand(qualified)).toThrow();
    const short=command();short.decisions[0].justification='   curto   ';
    expect(()=>decodeCommand(short)).toThrow();
    expect(hasIndividualReason(' a b c d e f g h i j ')).toBe(true);
    expect(hasIndividualReason('a b c d e f g h i')).toBe(false);
  });
});
