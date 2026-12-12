import {render,screen,fireEvent,waitFor,cleanup,within} from '@testing-library/react';
import {QueryClient,QueryClientProvider} from '@tanstack/react-query';
import {it,expect,vi} from '#test';
import {REVIEW_CONTRACT,type FramingReview,type RuntimeAppraisal,type RuntimeExecution} from '@aimob/contracts';
import {createMemoryClient} from '../client';
import wire from '../../../../protocols/ipc/0.1.0/wire-fixtures.json';
import {FramingPanel} from './FramingPanel';
import {Workbench} from './Workbench';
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

// Requisitos do 1.1.0 com o BG LM(1) qualificado: só a família autocorrelação muda.
const serialTest={id:'autocorrelation:breusch_godfrey_lm_1',path:'/diagnostics/autocorrelation/details/tests/breusch_godfrey',sha256:'b'.repeat(64),method:'breusch_godfrey_lm',variant:null,
  executionStatus:'completed',inferentialStatus:'qualified',qualificationStatus:'qualified',allowedProcedures:['statistical']};
const qualifiedRequirements={...frozenRequirements,contract:REVIEW_CONTRACT,families:frozenRequirements.families.map(family=>family.key!=='autocorrelation'?family:{...family,
  allowedProcedures:[...family.allowedProcedures,'statistical'],evidenceRefs:[...family.evidenceRefs,serialTest],
  signals:[{key:'breusch_godfrey_lm1',classification:'conditional_hypothesis',status:'not_rejected',reason:'BG LM(1): teste qualificado não rejeita.',evidenceRefs:[{...serialTest,id:'breusch_godfrey_lm_1',allowedProcedures:['graphical','manual']}]}]})};

it('oferece o teste executado em autocorrelação só quando os requisitos congelados o admitem',async()=>{
  const options=()=>[...(screen.getByLabelText('Procedimento de Autocorrelação') as HTMLSelectElement).options].map(option=>option.value);
  renderPanel({requirements:frozenRequirements});
  expect(options()).toEqual(['graphical','manual']);
  cleanup();
  const {record,recorded}=renderPanel({requirements:qualifiedRequirements});
  expect(options()).toEqual(['graphical','manual','statistical']);
  expect(screen.getByLabelText('Procedimento de Autocorrelação')).toHaveValue('manual');
  fireEvent.click(screen.getByRole('button',{name:'Registrar enquadramento profissional'}));
  await waitFor(()=>expect(record).toHaveBeenCalled());
  expect((recorded().diagnosticReviews as {key:string}[]).find(review=>review.key==='autocorrelation'))
    .toMatchObject({procedure:'manual',evidenceRef:{id:'autocorrelation:frozen_output'}});
});

it('a resposta estatística em autocorrelação nomeia o BG LM(1) qualificado',async()=>{
  const {record,recorded}=renderPanel({requirements:qualifiedRequirements});
  fireEvent.change(screen.getByLabelText('Procedimento de Autocorrelação'),{target:{value:'statistical'}});
  fireEvent.click(screen.getByRole('button',{name:'Registrar enquadramento profissional'}));
  await waitFor(()=>expect(record).toHaveBeenCalled());
  expect((recorded().diagnosticReviews as {key:string}[]).find(review=>review.key==='autocorrelation'))
    .toMatchObject({procedure:'statistical',evidenceRef:{id:serialTest.id,sha256:serialTest.sha256}});
});

it('conclusão copiada de procedimento que a execução não admite volta para rever',()=>{
  const serial={execution_status:'skipped',status:'manual',details:{tests:{breusch_godfrey:{execution_status:'completed',p_value:0.2,conditional_hypothesis_result:'not_rejected'}}}};
  const previous={id:'review-old',hash:'seal',document:{subjectId:subject,recordedAt:'2026-12-01T10:00:00Z',framing:{items:[]},activeElementIds:[],diagnosticEvidence:{autocorrelation:serial},
    diagnosticReviews:[{key:'autocorrelation',procedure:'statistical',conclusion:'accepted',justification:'BG LM(1) conferido.',references:[],evidenceIds:[]}]}} as unknown as FramingReview;
  const copy=(requirements:unknown)=>{
    renderPanel({requirements,diagnostics:{autocorrelation:serial},previousReviews:[previous],sample:[]});
    fireEvent.click(screen.getByRole('button',{name:'Partir da conferência anterior'}));
    const shown=['Procedimento','Conclusão'].map(name=>(screen.getByLabelText(`${name} de Autocorrelação`) as HTMLSelectElement).value);
    cleanup();
    return shown;
  };
  expect(copy(qualifiedRequirements)).toEqual(['statistical','accepted']);
  expect(copy(frozenRequirements)).toEqual(['graphical','']);
});

const cellOf=(table:HTMLElement,row:string,column:string)=>{
  const headers=within(table).getAllByRole('columnheader').map(header=>header.textContent);
  const line=within(table).getByRole('rowheader',{name:row}).closest('tr')!;
  return line.children[headers.indexOf(column)]!;
};

it('na bancada, pelo cliente em memória, a comparação clássica × robusta sai em tabela, sem JSON',async()=>{
  const appraisal=wire.responses.appraisal as unknown as RuntimeAppraisal;
  const execution=wire.responses.execution as unknown as RuntimeExecution;
  const client=createMemoryClient({appraisals:[appraisal],executions:{[appraisal.id]:[execution]}});
  render(<QueryClientProvider client={new QueryClient({defaultOptions:{queries:{retry:false}}})}><Workbench client={client} appraisal={appraisal} onSaved={()=>{}} /></QueryClientProvider>);
  fireEvent.click(screen.getByRole('button',{name:'Laudo'}));
  await screen.findByRole('option',{name:/Regressão · revisão/});
  fireEvent.change(screen.getByLabelText('Resultado para adoção'),{target:{value:execution.id}});
  const panel=(await screen.findByRole('heading',{name:'Enquadramento e conferência profissional'})).closest('section')!;
  expect(panel.querySelector('.runtime-json')).toBeNull();
  fireEvent.click(within(panel).getByText(/Comparação clássica e HC3 · apoio estatístico/));
  expect(within(panel).getByText(/Estimador robusto: HC3/)).toBeInTheDocument();
  expect(within(panel).getByText(/Política estatística, não normativa/)).toBeInTheDocument();
  expect(within(panel).getByText(/Situação geral: Concordância · conferência profissional exigida/)).toBeInTheDocument();
  const coefficients=within(panel).getByRole('table',{name:'Coeficientes: clássico e HC3'});
  expect(cellOf(coefficients,'area','Valor-p clássico')).toHaveTextContent(/^6,9466\d*E-22$/);
  expect(cellOf(coefficients,'area','Grau clássico')).toHaveTextContent('III');
  expect(cellOf(coefficients,'area','Valor-p robusto (HC3)')).toHaveTextContent(/^1,1108\d*E-21$/);
  expect(cellOf(coefficients,'area','Grau robusto')).toHaveTextContent('III');
  expect(cellOf(coefficients,'area','Máximo por grau')).toHaveTextContent('III ≤ 0,1 · II ≤ 0,2 · I ≤ 0,3');
  expect(cellOf(coefficients,'area','Situação')).toHaveTextContent('Concordância');
  const model=within(panel).getByRole('table',{name:'Significância global: clássica e HC3'});
  expect(cellOf(model,'Modelo','Valor-p clássico')).toHaveTextContent(/E-22$/);
  expect(cellOf(model,'Modelo','Máximo por grau')).toHaveTextContent('III ≤ 0,01 · II ≤ 0,02 · I ≤ 0,05');
  expect(cellOf(model,'Modelo','Situação')).toHaveTextContent('Concordância');
  expect(within(panel).getByText(/Comparação condicional \(p ≤ máximo do grau\); qualificação não estabelecida pelo cálculo/)).toBeInTheDocument();
  for(const header of panel.querySelectorAll('th'))expect(header.getAttribute('scope'),header.textContent??'').toMatch(/^(col|row)$/);
});

it('valor-p ausente na comparação robusta mostra o motivo, sem zero',()=>{
  const robust={estimator:'HC1',basis:'statistical_policy_not_normative',status:'inconclusive',requires_professional_review:true,model_status:'inconclusive',
    model_reason:'Teste global robusto não executado; conferência profissional do item 6 necessária.',
    items:[{variable:'area',classical_p_value:0.01,robust_p_value:null,status:'inconclusive'}]};
  renderPanel({evidence:{...evidence,robust_comparison:robust}});
  const coefficients=screen.getByRole('table',{name:'Coeficientes: clássico e HC1'});
  expect(cellOf(coefficients,'area','Valor-p clássico')).toHaveTextContent('0,01');
  expect(cellOf(coefficients,'area','Valor-p robusto (HC1)')).toHaveTextContent('Indisponível: valor-p não publicado pelo motor');
  expect(cellOf(coefficients,'area','Grau clássico')).toHaveTextContent('Não classificado nesta execução');
  expect(cellOf(coefficients,'area','Situação')).toHaveTextContent('Inconclusiva');
  const model=screen.getByRole('table',{name:'Significância global: clássica e HC1'});
  expect(cellOf(model,'Modelo','Valor-p robusto (HC1)')).toHaveTextContent('Indisponível: Teste global robusto não executado');
  expect(cellOf(model,'Modelo','Situação')).toHaveTextContent('Inconclusiva');
});

it('comparação histórica sem estimador nem itens diz o que falta e preserva os demais campos',()=>{
  renderPanel({evidence:{...evidence,robust_comparison:{status:'inconclusive',requires_professional_review:true,legacy_note:'Leitura anterior ao contrato.'}}});
  expect(screen.getByText(/Comparação clássica e robusta · apoio estatístico/)).toBeInTheDocument();
  expect(screen.getByText(/Estimador robusto: não publicado nesta execução/)).toBeInTheDocument();
  expect(screen.getByText('Nenhum coeficiente comparado nesta execução.')).toBeInTheDocument();
  const others=screen.getByRole('table',{name:'Outros campos publicados'});
  expect(within(others).getByRole('rowheader',{name:'legacy_note'}).nextElementSibling).toHaveTextContent('Leitura anterior ao contrato.');
});

it('rótulo de item é cabeçalho de linha e valor ausente diz o motivo publicado',()=>{
  const missing=structuredClone(evidence);
  missing.subjects[0]!.precision.relative_width=null as unknown as number;
  const frontier={variable:'area',value:900,sample_minimum:100,sample_maximum:500,extrapolated:true,representation_restriction_met:false,characteristic_limit_met:false,frontier_characteristic:null,frontier_value:null,value_variation_percent:null,unavailable_reason:'Fronteira fora do domínio amostral.'};
  const {container}=render(<FramingPanel evidence={missing} projection={{...projection,extrapolation_reason:'Extrapolação sem variação simultânea.',extrapolations:[frontier]}} diagnostics={diagnosticsEvidence} subjectId={subject} executionId="execution-exact" resultHash="result-exact" snapshotHash="snapshot-exact" editable professional="P" registration="R" evidenceFiles={[]} transformed={false} onRecord={async()=>{}} />);
  for(const header of container.querySelectorAll('th'))expect(header).toHaveAttribute('scope');
  const items=screen.getByRole('table',{name:'Itens da Tabela 1'});
  expect(within(items).getByRole('rowheader',{name:/2\. Dados efetivamente utilizados/})).toHaveAttribute('scope','row');
  expect(screen.getByText(/amplitude Indisponível: Precisão exige IC de 80%/)).toBeVisible();
  const frontiers=screen.getByRole('table',{name:'Fronteiras da projeção'});
  expect(within(frontiers).getByRole('rowheader',{name:'area'}).closest('tr')).toHaveTextContent('Indisponível: Fronteira fora do domínio amostral.');
  expect(screen.getByText(/Variação simultânea: Indisponível: Extrapolação sem variação simultânea\./)).toBeVisible();
  expect(items).not.toHaveTextContent('—');
});
