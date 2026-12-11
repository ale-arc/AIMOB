import {render,screen,fireEvent,waitFor,cleanup} from '@testing-library/react';
import {it,expect,vi} from '#test';
import type {FramingReview} from '@aimob/contracts';
import {FramingPanel} from './FramingPanel';
import {panelRegistryProbe} from '../test/panel-registry';
import frozenRequirements from './fixtures/review-requirements-v1.json';

const subject='79f6f6fb-a8b1-4529-a482-fcf96ed1b4c4';
const requirements=(prefix:string)=>({I:`${prefix} I`,II:`${prefix} II`,III:`${prefix} III`});
const evidence={profile:{profileId:'NBR14653-2',profileVersion:'2011.v5',profileHash:'sealed-profile',classification:'official',label:'ABNT NBR 14653-2:2011'},is_final:false,overall_grade:null,classification:'candidate',pending_professional_review:true,
  subjects:[{subject_property_id:subject,candidate_grade:null,points:11,is_final:false,reference_id:'NBR2-9.2.1-T2',items:[
    {id:'1',key:'characterization',evaluation:'professional',status:'professional',candidate_grade:null,points:0,reference_id:'NBR2-9.2.1-T1',criteria:{III:'Todas as variáveis analisadas',II:'Variáveis do modelo',I:'Paradigma'},requirement_by_grade:requirements('Caracterização')},
    {id:'2',key:'effective_data_count',evaluation:'automatic',status:'met',candidate_grade:'II',points:2,reference_id:'NBR2-9.2.1-T1',observed:9,requirement_by_grade:requirements('Dados')},
    {id:'3',key:'market_data_identification',evaluation:'professional',status:'professional',candidate_grade:null,points:0,reference_id:'NBR2-9.2.1-T1',criteria:{III:'Fotos e observação local',II:'Todas as variáveis',I:'Variáveis utilizadas'},requirement_by_grade:requirements('Identificação')},
  ],precision:{grade:null,state:'unavailable',reason:'Precisão exige IC de 80%; a execução usou 90%.',reference_id:'NBR2-9.2.3-T5',relative_width:12,confidence_level:0.9}}],robust_comparison:{status:'inconclusive',requires_professional_review:true},normative_warning:'Candidato sujeito a julgamento.'};
const projection={subject_property_id:subject,point_estimate:140,extrapolation_grade:'III',extrapolations:[]};
const normality=(p:number)=>({name:'Normalidade dos resíduos',statistic:1.2,p_value:p,status:p>=0.05?'met':'warning',execution_status:'completed',message:'Teste D\'Agostino-Pearson.',details:{significance_level:0.05}});
const diagnosticsEvidence={normality:normality(0.31),autocorrelation:{execution_status:'skipped',status:'manual'}};
const labels=['Normalidade','Homocedasticidade','Influência','Autocorrelação','Multicolinearidade','Valores atípicos','Comparação clássica e robusta'];

function renderPanel(extra:Partial<Parameters<typeof FramingPanel>[0]>={}){
  let recorded:Record<string,unknown>={};
  const record=vi.fn(async(input:unknown)=>{recorded=input as Record<string,unknown>;});
  render(<FramingPanel evidence={evidence} projection={projection} diagnostics={diagnosticsEvidence} subjectId={subject} executionId="execution-exact" resultHash="result-exact" snapshotHash="snapshot-exact" editable professional="Profissional declarado" registration="DECLARADO" evidenceFiles={[]} transformed={false} onRecord={record} {...extra} />);
  return {record,recorded:()=>recorded};
}

it('confere o candidato e envia julgamento vinculado, sem calcular grau na interface',async()=>{
  const {record,recorded}=renderPanel();
  expect(screen.getByText(/Precisão exige IC de 80/)).toBeVisible();
  fireEvent.change(screen.getByLabelText('Grau do item 1'),{target:{value:'II'}});
  fireEvent.change(screen.getByLabelText('Grau do item 3'),{target:{value:'II'}});
  fireEvent.change(screen.getByLabelText(/Justificativa do item 1/),{target:{value:'Caracterização conferida com a documentação do imóvel.'}});
  fireEvent.change(screen.getByLabelText(/Justificativa do item 3/),{target:{value:'Amostra identificada nas referências originais.'}});
  fireEvent.change(screen.getByLabelText('Grau final de fundamentação'),{target:{value:'II'}});
  fireEvent.change(screen.getByLabelText('Justificativa do enquadramento'),{target:{value:'Enquadramento profissional pelos itens registrados.'}});
  fireEvent.change(screen.getByLabelText('Justificativa da precisão'),{target:{value:'IC90 permanece sem grau; limitações registradas.'}});
  for(const label of labels){
    fireEvent.change(screen.getByLabelText(`Análise de ${label}`),{target:{value:`Conferência manual de ${label} e de suas limitações.`}});
    fireEvent.change(screen.getByLabelText(`Conclusão de ${label}`),{target:{value:'accepted_with_limitations'}});
  }
  fireEvent.click(screen.getByRole('button',{name:'Registrar enquadramento profissional'}));
  await waitFor(()=>expect(record).toHaveBeenCalled());
  expect(recorded()).toMatchObject({executionId:'execution-exact',subjectId:subject,resultHash:'result-exact',snapshotHash:'snapshot-exact',profileHash:'sealed-profile',finalGrade:'II'});
  expect(recorded()).not.toHaveProperty('marketDataEvidence');
  expect(recorded()).not.toHaveProperty('sourceReviewId');
});

it('explica cada item pelos graus I, II e III e exige justificativa do item abaixo do grau final',()=>{
  renderPanel();
  for(const grade of ['I','II','III'])expect(screen.getByRole('columnheader',{name:`Exigência grau ${grade}`})).toBeVisible();
  expect(screen.getByRole('cell',{name:'Dados III'})).toBeVisible();
  expect(screen.getByRole('cell',{name:'9'})).toBeVisible();
  expect(screen.getByLabelText('Justificativa do item 2 (opcional)')).toBeVisible();
  fireEvent.change(screen.getByLabelText('Grau final de fundamentação'),{target:{value:'III'}});
  expect(screen.getByLabelText('Justificativa do item 2 (obrigatória)')).toBeVisible();
});

it('abre o teste executado com fatos do motor e sem conclusão pré-selecionada',async()=>{
  const {record,recorded}=renderPanel();
  expect(screen.getByLabelText('Procedimento de Normalidade')).toHaveValue('statistical');
  expect(screen.getByText(/valor-p 0,31 · limiar 0,05 · status dentro do limiar/)).toBeVisible();
  expect((screen.getByLabelText('Análise de Normalidade') as HTMLTextAreaElement).value).toContain('Teste executado no motor na execução execution-exact');
  expect(screen.getByLabelText('Procedimento de Autocorrelação')).toHaveValue('manual');
  for(const label of labels)expect(screen.getByLabelText(`Conclusão de ${label}`)).toHaveValue('');
  fireEvent.click(screen.getByRole('button',{name:'Registrar enquadramento profissional'}));
  await waitFor(()=>expect(record).toHaveBeenCalled());
  expect((recorded().diagnosticReviews as {conclusion:string}[]).every(review=>review.conclusion==='')).toBe(true);
});

it('só copia a conferência anterior pela ação explícita e marca o que mudou',async()=>{
  expect(renderPanel().record).not.toHaveBeenCalled();
  expect(screen.queryByRole('button',{name:'Partir da conferência anterior'})).toBeNull();
  cleanup();
  const previous={id:'review-old',hash:'seal',document:{executionId:'execution-old',subjectId:subject,resultHash:'r',snapshotHash:'s',profileHash:'sealed-profile',actorId:'local',recordedAt:'2026-12-01T10:00:00Z',professionalName:'P',professionalRegistration:'R',
    framing:{final_grade:'II',candidate_grade:'II',points:12,is_final:true,items:[{id:'2',candidate_grade:'II',status:'met'}]},finalGrade:'II',justification:'Enquadramento anterior registrado.',activeElementIds:[],
    itemJudgments:[{itemId:'1',grade:'II',justification:'Caracterização conferida antes.',references:['NBR2-9.2.1-T1:item1'],evidenceIds:[]}],
    diagnosticReviews:[{key:'normality',procedure:'statistical',conclusion:'accepted',justification:'Resíduos conferidos.',references:['NBR2-A.2'],evidenceIds:[]},{key:'influence',procedure:'manual',conclusion:'accepted',justification:'Influência conferida.',references:['NBR2-A.2'],evidenceIds:[]}],
    diagnosticEvidence:{normality:normality(0.01)}}} as unknown as FramingReview;
  const {record,recorded}=renderPanel({previousReviews:[previous],sample:[]});
  expect(screen.getByLabelText(/Justificativa do item 1/)).toHaveValue('');
  fireEvent.click(screen.getByRole('button',{name:'Partir da conferência anterior'}));
  expect(screen.getByLabelText(/Justificativa do item 1/)).toHaveValue('Caracterização conferida antes.');
  expect(screen.getByLabelText('Grau do item 1')).toHaveValue('II');
  expect(screen.getByLabelText('Conclusão de Normalidade')).toHaveValue('');
  expect(screen.getByLabelText('Conclusão de Influência')).toHaveValue('accepted');
  expect(screen.getAllByText(/Rever: a evidência mudou/).length).toBeGreaterThan(0);
  expect(screen.getAllByText(/Copiado da conferência review-old/).length).toBeGreaterThan(0);
  fireEvent.click(screen.getByRole('button',{name:'Registrar enquadramento profissional'}));
  await waitFor(()=>expect(record).toHaveBeenCalled());
  expect(recorded()).toMatchObject({sourceReviewId:'review-old',finalGrade:'II'});
});

it('o julgamento em redação é rascunho recuperável da mesma execução e avaliando, encerrado só pelo registro',async()=>{
  const {Registry,drafts}=panelRegistryProbe();
  let fail=true;
  const record=vi.fn(async()=>{if(fail)throw new Error('Registro recusado pelo núcleo.');});
  const panel=(shown:boolean)=><Registry>{shown&&<FramingPanel evidence={evidence} projection={projection} diagnostics={diagnosticsEvidence} subjectId={subject} executionId="execution-exact" resultHash="result-exact" snapshotHash="snapshot-exact" editable professional="P" registration="R" evidenceFiles={[]} transformed={false} onRecord={record} />}</Registry>;
  const view=render(panel(true));
  expect(drafts()).toEqual({});
  fireEvent.change(screen.getByLabelText('Justificativa do enquadramento'),{target:{value:'Fundamentação em redação.'}});
  const key=`framing:execution-exact/result-exact/${subject}`;
  expect(Object.keys(drafts())).toEqual([key]);
  view.rerender(panel(false));view.rerender(panel(true));
  expect(screen.getByLabelText('Justificativa do enquadramento')).toHaveValue('Fundamentação em redação.');
  fireEvent.click(screen.getByRole('button',{name:'Registrar enquadramento profissional'}));
  expect(await screen.findByText('Registro recusado pelo núcleo.')).toBeInTheDocument();
  expect(Object.keys(drafts())).toEqual([key]);
  fail=false;
  fireEvent.click(screen.getByRole('button',{name:'Registrar enquadramento profissional'}));
  await waitFor(()=>expect(drafts()).toEqual({}));
  expect(record).toHaveBeenCalledTimes(2);
});

it('no regime congelado o rascunho recuperável guarda o procedimento escolhido entre os admitidos',()=>{
  const {Registry,drafts}=panelRegistryProbe();
  const panel=(shown:boolean)=><Registry>{shown&&<FramingPanel evidence={evidence} projection={projection} requirements={frozenRequirements} diagnostics={diagnosticsEvidence} subjectId={subject} executionId="execution-exact" resultHash="result-exact" snapshotHash="snapshot-exact" editable professional="P" registration="R" evidenceFiles={[]} transformed={false} onRecord={vi.fn(async()=>{})} />}</Registry>;
  const view=render(panel(true));
  const procedure=()=>screen.getByLabelText('Procedimento de Normalidade') as HTMLSelectElement;
  expect(procedure().value).toBe('graphical');
  fireEvent.change(procedure(),{target:{value:'manual'}});
  expect(Object.keys(drafts())).toEqual([`framing:execution-exact/result-exact/${subject}`]);
  view.rerender(panel(false));view.rerender(panel(true));
  expect([...procedure().options].map(option=>option.value)).toEqual(['graphical','manual']);
  expect(procedure().value).toBe('manual');
});

it('no regime de revisão oferece só os procedimentos admitidos e envia as identidades congeladas',async()=>{
  const {record,recorded}=renderPanel({requirements:frozenRequirements});
  expect(screen.getAllByText('Obrigação normativa')).toHaveLength(6);
  expect(screen.getByText('Complemento opcional')).toBeVisible();
  const procedure=screen.getByLabelText('Procedimento de Normalidade') as HTMLSelectElement;
  expect([...procedure.options].map(option=>option.value)).toEqual(['graphical','manual']);
  expect(procedure.value).toBe('graphical');
  fireEvent.change(screen.getByLabelText(/Justificativa do item 1/),{target:{value:'Caracterização conferida com a documentação do imóvel.'}});
  fireEvent.change(screen.getByLabelText(/Justificativa do item 3/),{target:{value:'Amostra identificada nas referências originais.'}});
  fireEvent.change(screen.getByLabelText('Justificativa do enquadramento'),{target:{value:'Ato negativo: normalidade rejeitada após o exame gráfico.'}});
  for(const label of labels.slice(0,6)){
    fireEvent.change(screen.getByLabelText(`Análise de ${label}`),{target:{value:`Conferência gráfica de ${label} e de suas limitações.`}});
    fireEvent.change(screen.getByLabelText(`Conclusão de ${label}`),{target:{value:label==='Normalidade'?'rejected':'accepted_with_limitations'}});
  }
  fireEvent.click(screen.getByRole('button',{name:'Registrar enquadramento profissional'}));
  await waitFor(()=>expect(record).toHaveBeenCalled());
  const sent=recorded() as {requirementsRef:{requirementsHash:string};diagnosticReviews:{key:string;conclusion:string;evidenceRef:{id:string}}[]};
  expect(sent.requirementsRef.requirementsHash).toBe(frozenRequirements.requirementsHash);
  // The optional complement without a conclusion is not sent; the others carry their evidence.
  expect(sent.diagnosticReviews.map(review=>review.key)).not.toContain('robust_comparison');
  expect(sent.diagnosticReviews[0]).toMatchObject({key:'normality',conclusion:'rejected',evidenceRef:{id:'normality:frozen_output'}});
});
