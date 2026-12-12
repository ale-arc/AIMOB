import {describe,it,expect} from '#test';
import {draftFromReview,engineDraft} from './framing-draft';

const normality=(p:number)=>({name:'Normalidade dos resíduos',statistic:1.2,p_value:p,status:p>=0.05?'met':'warning',execution_status:'completed',message:'Teste D\'Agostino-Pearson.',details:{significance_level:0.05}});
const items=[
  {id:'1',evaluation:'professional',candidate_grade:null,status:'professional'},
  {id:'2',evaluation:'automatic',candidate_grade:'II',status:'met'},
  {id:'3',evaluation:'professional',candidate_grade:null,status:'professional'},
];
const statement=(justification:string,evidenceIds:string[]=[])=>({justification,references:['NBR2-A.2'],evidenceIds});
const sealed={id:'review-1',document:{
  finalGrade:'II',justification:'Enquadramento anterior registrado.',activeElementIds:['E-1','E-2'],
  framing:{items:[{id:'1',candidate_grade:'II',status:'professional_recorded'},{id:'2',candidate_grade:'II',status:'met'},{id:'3',candidate_grade:'II',status:'professional_recorded'}]},
  itemJudgments:[{itemId:'1',grade:'II',...statement('Caracterização conferida.',['kept','gone'])},{itemId:'2',grade:null,...statement('Quantidade conferida.')},{itemId:'3',grade:'II',...statement('Amostra identificada.')}],
  diagnosticReviews:[{key:'normality',procedure:'statistical',conclusion:'accepted',...statement('Resíduos conferidos.')}],
  diagnosticEvidence:{normality:normality(0.4)},
}};
const context=(overrides:Partial<Parameters<typeof draftFromReview>[1]>={})=>({items,diagnostics:{normality:normality(0.4)},activeElementIds:['E-2','E-1'],evidenceIds:new Set(['kept']),...overrides});

describe('rascunho da conferência',()=>{
  it('parte do teste executado sem escolher conclusão',()=>{
    const draft=engineDraft({normality:normality(0.31),autocorrelation:{execution_status:'skipped'}},['normality','autocorrelation'],'exec-1');
    expect(draft.procedures).toEqual({normality:'statistical',autocorrelation:'manual'});
    expect(draft.texts.normality).toContain('exec-1');
    expect(draft.texts.normality).toContain('valor-p 0,31');
    expect(draft.texts.normality).toContain('limiar 0,05');
    expect(draft.texts.autocorrelation).toBeUndefined();
  });
  it('copia item e diagnóstico inalterados, mostrando a origem, e descarta evidência ausente',()=>{
    const draft=draftFromReview(sealed,context());
    expect(draft.sourceReviewId).toBe('review-1');
    expect(draft.grades).toEqual({'1':'II','3':'II'});
    expect(draft.conclusions.normality).toBe('accepted');
    expect(draft.marks).toMatchObject({'1':'copied','2':'copied','3':'copied',normality:'copied'});
    expect(draft.selectedFiles['1']).toEqual(['kept']);
    expect(draft.finalGrade).toBe('II');
  });
  it('p-valor que cruza o limiar volta sem conclusão e com marca rever',()=>{
    const draft=draftFromReview(sealed,context({diagnostics:{normality:normality(0.01)}}));
    expect(draft.conclusions.normality).toBe('');
    expect(draft.marks.normality).toBe('review');
    expect(draft.texts.normality).toBe('Resíduos conferidos.');
  });
  it('elemento excluído revê o item 3 e os diagnósticos; grau candidato alterado revê o item automático',()=>{
    const draft=draftFromReview(sealed,context({activeElementIds:['E-1'],items:items.map(item=>item.id==='2'?{...item,candidate_grade:'I'}:item)}));
    expect(draft.marks).toMatchObject({'1':'copied','2':'review','3':'review',normality:'review'});
    expect(draft.grades['3']).toBe('');
    expect(draft.grades['1']).toBe('II');
    expect(draft.conclusions.normality).toBe('');
  });
  it('teste que deixou de ser executado volta a procedimento manual para rever',()=>{
    const draft=draftFromReview(sealed,context({diagnostics:{normality:{...normality(0.4),execution_status:'skipped',status:'manual'}}}));
    expect(draft.procedures.normality).toBe('manual');
    expect(draft.marks.normality).toBe('review');
  });
  it('autocorrelação estatística segue o BG LM(1): mantém a conclusão com a mesma decisão e a revê quando ela muda ou o teste some',()=>{
    const serial=(result:string|null)=>({execution_status:'skipped',status:'manual',details:{tests:{breusch_godfrey:{
      execution_status:result?'completed':'skipped',p_value:result?0.2:null,conditional_hypothesis_result:result}}}});
    const review={id:'review-2',document:{activeElementIds:['E-1','E-2'],diagnosticEvidence:{autocorrelation:serial('not_rejected')},
      diagnosticReviews:[{key:'autocorrelation',procedure:'statistical',conclusion:'accepted',...statement('BG LM(1) conferido.')}]}};
    const copied=(result:string|null)=>{
      const draft=draftFromReview(review,context({diagnostics:{autocorrelation:serial(result)}}));
      return [draft.procedures.autocorrelation,draft.conclusions.autocorrelation,draft.marks.autocorrelation];
    };
    expect(copied('not_rejected')).toEqual(['statistical','accepted','copied']);
    expect(copied('rejected')).toEqual(['statistical','','review']);
    expect(copied(null)).toEqual(['manual','','review']);
  });
});
