import {describe,expect,it} from 'bun:test';
import {Schema} from 'effect';
import {HISTORICAL_REVIEW_CONTRACT,REVIEW_CONTRACT,reviewContractSchema,runtimeReviewRequirementsSchema} from '../src/framing-requirements.js';

const bgPath='/diagnostics/autocorrelation/details/tests/breusch_godfrey';
const frozen={id:'autocorrelation:frozen_output',path:'/diagnostics/autocorrelation',sha256:'a'.repeat(64),method:'autocorrelation',variant:null,
  executionStatus:'unavailable',inferentialStatus:'unqualified',qualificationStatus:'not_established',allowedProcedures:['graphical','manual']};
const signal={id:'breusch_godfrey_lm_1',path:bgPath,sha256:'b'.repeat(64),method:'breusch_godfrey_lm',variant:null,
  executionStatus:'completed',inferentialStatus:'qualified',qualificationStatus:'qualified',allowedProcedures:['graphical','manual']};
const bg={...signal,id:'autocorrelation:breusch_godfrey_lm_1',allowedProcedures:['statistical']};
const unavailable={...signal,executionStatus:'unavailable',inferentialStatus:'unqualified',qualificationStatus:'not_established'};
type Options={contract?:{version:string;sha256:string};key?:string;procedures?:string[];evidence?:unknown[];signal?:unknown};
const requirements=({contract=REVIEW_CONTRACT,key='autocorrelation',procedures=['graphical','manual','statistical'],evidence=[frozen,bg],signal:carried=signal}:Options={})=>({
  contract,requirementsHash:'c'.repeat(64),profile:{profileId:'NBR14653-2',profileVersion:'2011.v5',profileHash:'d'.repeat(64)},policy:{},allowedReferenceIds:['NBR2-A.2.1.4'],
  families:[{key,label:'Autocorrelação',relevance:'normative_requirement',required:true,reason:'Exame profissional.',referenceIds:['NBR2-A.2.1.4'],allowedProcedures:procedures,evidenceRefs:evidence,
    signals:[{key:'breusch_godfrey_lm1',classification:'conditional_hypothesis',status:'not_rejected',reason:'BG LM(1): teste qualificado.',evidenceRefs:[carried]}]}],
});
const decode=(value:unknown)=>Schema.decodeUnknownSync(runtimeReviewRequirementsSchema)(value);

describe('procedimento estatístico na família autocorrelação',()=>{
  it('reconhece os dois contratos selados e nenhum outro par de versão e selo',()=>{
    const contract=Schema.decodeUnknownSync(reviewContractSchema);
    expect(contract(REVIEW_CONTRACT)).toEqual(REVIEW_CONTRACT);
    expect(contract(HISTORICAL_REVIEW_CONTRACT)).toEqual(HISTORICAL_REVIEW_CONTRACT);
    expect(()=>contract({version:'1.1.0',sha256:HISTORICAL_REVIEW_CONTRACT.sha256})).toThrow();
  });
  it('o 1.1.0 o admite sobre o BG LM(1) qualificado',()=>{
    expect(decode(requirements()).families[0]!.allowedProcedures).toEqual(['graphical','manual','statistical']);
  });
  it('o 1.0.0 o recusa, mesmo com o BG qualificado, e segue lendo a família sem ele',()=>{
    expect(()=>decode(requirements({contract:HISTORICAL_REVIEW_CONTRACT}))).toThrow('protocolo de revisão 1.0.0');
    expect(()=>decode(requirements({contract:HISTORICAL_REVIEW_CONTRACT,procedures:['graphical','manual'],evidence:[frozen]}))).not.toThrow();
  });
  it('o 1.1.0 o recusa sem o BG qualificado e em outra família',()=>{
    expect(()=>decode(requirements({signal:unavailable}))).toThrow('sem teste qualificado');
    expect(()=>decode(requirements({key:'normality'}))).toThrow('sem teste qualificado');
    expect(()=>decode(requirements({signal:unavailable,procedures:['graphical','manual'],evidence:[frozen]}))).not.toThrow();
  });
  it('o 1.1.0 recusa evidência que não é o teste congelado ou que some com ele',()=>{
    for(const evidence of [[frozen],[frozen,{...bg,sha256:'e'.repeat(64)}],[{...frozen,allowedProcedures:['statistical']}],[frozen,{...bg,qualificationStatus:'not_established'}]])
      expect(()=>decode(requirements({evidence}))).toThrow('divergente do teste qualificado');
    expect(()=>decode(requirements({evidence:[frozen],procedures:['graphical','manual']}))).toThrow('divergente do teste qualificado');
  });
});
