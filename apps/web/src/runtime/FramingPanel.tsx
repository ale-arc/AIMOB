import {useState,type SetStateAction} from 'react';
import {Option,Schema} from 'effect';
import {runtimeFramingEvidenceSchema,framingProjectionSchema,runtimeReviewRequirementsSchema,type RuntimeDocument,type FramingReview,type ReviewFamily} from '@aimob/contracts';
import {draftFromReview,engineDraft,engineExecuted,diagnosticThreshold,diagnosticStatusLabel,type FramingDraft} from './framing-draft';
import {usePanelDraft} from './panel-drafts';
import {RobustComparisonTables} from './RobustComparison';
import {field,text} from './json-read';
import {formatOrReason} from './numeric-format';

const diagnostics=[['normality','Normalidade'],['homoscedasticity','Homocedasticidade'],['influence','Influência'],['autocorrelation','Autocorrelação'],['multicollinearity','Multicolinearidade'],['outliers','Valores atípicos'],['robust_comparison','Comparação clássica e robusta']] as const;
const diagnosticKeys=diagnostics.map(([key])=>key);
const additional=[['full_report_modality','Modalidade completa do laudo'],['model_market_coherence_and_elasticities','Coerência de mercado e elasticidades'],['complete_market_addresses_and_sources','Endereços completos e fontes'],['adopted_central_tendency','Adoção da estimativa de tendência central']] as const;
const names:Record<string,string>={characterization:'Caracterização do avaliando',effective_data_count:'Dados efetivamente utilizados',market_data_identification:'Identificação da amostra',extrapolation:'Extrapolação',regressor_significance:'Significância dos regressores',model_significance:'Significância global'};
const criteria:Record<string,string>={complete_all_analyzed_variables:'Completa para todas as variáveis analisadas',complete_model_variables:'Completa para as variáveis do modelo',paradigm_situation:'Situação paradigma',all_analyzed_data_variables_photo_and_locally_observed_characteristics:'Todos os dados e variáveis, com foto e observação local',all_analyzed_data_variables:'Todos os dados e variáveis analisados',effectively_used_data_variables:'Dados e variáveis efetivamente utilizados'};
const grades=['I','II','III'] as const;
const rank=(grade:string|null|undefined)=>grade?grades.indexOf(grade as typeof grades[number])+1:0;
const UNPUBLISHED='não publicado pelo motor';
const format=(value:unknown,reason:string|null|undefined=UNPUBLISHED)=>formatOrReason(value,reason??UNPUBLISHED,4);
const observedText=(value:unknown)=>typeof value==='number'?format(value):value==null?'Observado não publicado pelo motor':String(value);
type Props={evidence:unknown;projection:unknown;requirements?:unknown;diagnostics?:Record<string,unknown>;subjectId:string;executionId:string;resultHash:string;snapshotHash:string;professional:string;registration:string;editable:boolean;transformed:boolean;evidenceFiles:NonNullable<RuntimeDocument['evidence']>;sample?:RuntimeDocument['sample'];previousReviews?:readonly FramingReview[];onRecord:(input:unknown)=>Promise<void>};

const relevanceLabels:Record<ReviewFamily['relevance'],string>={normative_requirement:'Obrigação normativa',relevant_signal:'Sinal pertinente — resolução obrigatória',optional_complement:'Complemento opcional'};
const procedureLabels:Record<string,string>={manual:'Análise manual documentada',graphical:'Análise gráfica',statistical:'Teste executado no motor'};

/** Frozen relevance of one family: obligation, signals and the procedures the evidence admits. */
function FamilyRequirementNote({family}:{family:ReviewFamily}){
  return <div className="runtime-notice"><p><strong>{relevanceLabels[family.relevance]}</strong>{family.required?' · revisão obrigatória':' · revisão facultativa'}</p><p>{family.reason}</p>
    {family.signals.length>0&&<ul>{family.signals.map(signal=><li key={signal.key}>{signal.reason}</li>)}</ul>}</div>;
}

export function FramingPanel(props:Props){
  const evidence=Option.getOrUndefined(Schema.decodeUnknownOption(runtimeFramingEvidenceSchema)(props.evidence));
  const projection=Option.getOrUndefined(Schema.decodeUnknownOption(framingProjectionSchema)(props.projection));
  const subject=evidence?.subjects.find(s=>s.subject_property_id===props.subjectId);
  const requirements=props.requirements==null?undefined:Option.getOrUndefined(Schema.decodeUnknownOption(runtimeReviewRequirementsSchema)(props.requirements));
  const familyOf=(key:string)=>requirements?.families.find(family=>family.key===key);
  // Under the frozen regime only the admitted procedures are offered; an engine default that
  // the evidence does not admit falls back to the graphical analysis.
  const allowedProcedures=(key:string):readonly string[]=>familyOf(key)?.allowedProcedures??['manual','graphical','statistical'];
  // Each answer names the frozen evidence its procedure examines.
  const evidenceRef=(key:string)=>{const refs=familyOf(key)?.evidenceRefs;const examined=refs?.find(({allowedProcedures:admits})=>admits.some(value=>value===(procedures[key]??'manual')))??refs?.[0];
    return examined?{evidenceRef:{id:examined.id,sha256:examined.sha256}}:{};};
  const admitted=(proposed:Record<string,string>)=>{const next={...proposed};
    for(const key of diagnosticKeys)if(!allowedProcedures(key).includes(next[key]??'manual'))next[key]='graphical';return next;};
  const base=engineDraft(props.diagnostics??{},diagnosticKeys,props.executionId);
  const engine={...base,procedures:admitted(base.procedures)};
  // O rascunho do julgamento é recuperável e só volta à mesma execução, resultado e avaliando.
  const [draft,setDraft,clearDraft]=usePanelDraft<FramingDraft>(`framing:${props.executionId}/${props.resultHash}/${props.subjectId}`,()=>({
    grades:{},texts:engine.texts,procedures:engine.procedures,conclusions:{},selectedFiles:{},finalGrade:'',reason:'',precisionReason:'',estimand:'',limitations:'',marks:{},sourceReviewId:''}));
  const draftField=<K extends keyof FramingDraft>(name:K)=>(next:SetStateAction<FramingDraft[K]>)=>setDraft(current=>({...current,[name]:typeof next==='function'?(next as (value:FramingDraft[K])=>FramingDraft[K])(current[name]):next}));
  const {grades:itemGrades,texts,procedures,conclusions,selectedFiles,marks,finalGrade,reason,precisionReason,estimand,limitations}=draft;
  const setItemGrades=draftField('grades');const setTexts=draftField('texts');const setProcedures=draftField('procedures');const setConclusions=draftField('conclusions');const setSelectedFiles=draftField('selectedFiles');
  const setFinalGrade=draftField('finalGrade');const setReason=draftField('reason');const setPrecisionReason=draftField('precisionReason');const setEstimand=draftField('estimand');const setLimitations=draftField('limitations');
  const source:FramingReview|undefined=props.previousReviews?.find(review=>review.id===draft.sourceReviewId);
  const [pending,setPending]=useState(false);const [error,setError]=useState('');
  if(!subject||!evidence||!projection)return <p className="runtime-notice">Enquadramento indisponível nesta execução. Execute novamente para produzir o dossiê versionado.</p>;
  const files=props.evidenceFiles.filter(file=>file.subjectIds.includes(props.subjectId));
  const active=(props.sample??[]).filter(row=>!row.excluded);
  const previous=[...(props.previousReviews??[])].filter(review=>review.document.subjectId===props.subjectId).sort((a,b)=>b.document.recordedAt.localeCompare(a.document.recordedAt))[0];
  const effectiveGrade=(item:typeof subject.items[number])=>item.evaluation==='professional'?itemGrades[item.id]||null:item.candidate_grade;
  const needsJustification=(item:typeof subject.items[number])=>{const grade=effectiveGrade(item);return item.evaluation==='professional'||!grade||(finalGrade!==''&&rank(grade)<rank(finalGrade));};
  const statement=(key:string,reference:string)=>({justification:texts[key]??'',references:[reference],evidenceIds:selectedFiles[key]??[]});
  const setText=(key:string,value:string)=>setTexts(current=>({...current,[key]:value}));
  const origin=(key:string)=>marks[key]==='review'?<small className="runtime-error">Rever: a evidência mudou desde a conferência {source?.id}.</small>:marks[key]==='copied'?<small>Copiado da conferência {source?.id} ({source?.document.recordedAt}).</small>:null;
  const chooseFiles=(key:string)=><fieldset><legend>Evidências do avaliando</legend>{files.length?files.map(file=><label className="runtime-checkbox" key={file.id}><input type="checkbox" checked={(selectedFiles[key]??[]).includes(file.id)} onChange={e=>setSelectedFiles(current=>({...current,[key]:e.target.checked?[...(current[key]??[]),file.id]:(current[key]??[]).filter(id=>id!==file.id)}))} />{file.originalName} · {file.origin}</label>):<small>Nenhum anexo nesta revisão. As referências aos itens e a fundamentação escrita permanecem obrigatórias.</small>}</fieldset>;
  function copyPrevious(){
    if(!previous||!subject)return;
    const copied=draftFromReview(previous,{items:subject.items,diagnostics:{...props.diagnostics,robust_comparison:evidence?.robust_comparison},activeElementIds:active.map(row=>row.id),evidenceIds:new Set(props.evidenceFiles.map(file=>file.id))});
    const next=admitted({...engine.procedures,...copied.procedures});
    // A conclusion reached by a procedure this execution does not admit is reviewed, not kept.
    const refused=Object.keys(copied.procedures).filter(key=>next[key]!==copied.procedures[key]);
    setDraft({...copied,texts:{...engine.texts,...copied.texts},procedures:next,sourceReviewId:previous.id,
      conclusions:{...copied.conclusions,...Object.fromEntries(refused.map(key=>[key,'']))},
      marks:{...copied.marks,...Object.fromEntries(refused.map(key=>[key,'review' as const]))}});
  }
  async function record(){
    if(!evidence||!subject)return;
    setPending(true);setError('');
    try{await props.onRecord({executionId:props.executionId,subjectId:props.subjectId,resultHash:props.resultHash,snapshotHash:props.snapshotHash,profileHash:evidence.profile.profileHash,
      professionalName:props.professional,professionalRegistration:props.registration,finalGrade:finalGrade||null,justification:reason,
      itemJudgments:subject.items.filter(item=>item.evaluation==='professional'||(texts[item.id]??'').trim()).map(item=>({itemId:item.id,grade:item.evaluation==='professional'?itemGrades[item.id]||null:null,...statement(item.id,`${item.reference_id}:item${item.id}`)})),
      diagnosticReviews:diagnostics.filter(([key])=>!requirements||familyOf(key)?.required||conclusions[key]).map(([key])=>({key,procedure:procedures[key]??'manual',conclusion:conclusions[key]??'',...statement(key,key==='autocorrelation'?'NBR2-A.2.1.4':'NBR2-A.2'),
        ...evidenceRef(key)})),
      ...(requirements?{requirementsRef:{contract:requirements.contract,requirementsHash:requirements.requirementsHash}}:{}),
      additionalRequirements:finalGrade==='III'?additional.map(([key])=>({key,...statement(key,'NBR2-9.2.1.1')})):[],
      precisionJustification:subject.precision.state==='classified'?null:{justification:precisionReason,references:[subject.precision.reference_id],evidenceIds:[]},
      transformedEstimand:props.transformed?{estimand,limitations}:null,
      ...(source?{sourceReviewId:source.id}:{})});
      clearDraft();
    }catch(caught){setError(caught instanceof Error?caught.message:'Não foi possível registrar a conferência.');}finally{setPending(false);}
  }
  const unidentified=active.filter(row=>!row.address?.trim()||!row.observedLocally||!row.photoEvidenceIds?.length);
  return <section className="runtime-card"><h2>Enquadramento e conferência profissional</h2><p>{evidence.profile.label} · {evidence.profile.profileVersion} · selo {evidence.profile.profileHash}</p><p className="runtime-notice">{evidence.normative_warning}</p>
    <div className="runtime-table-wrap"><table aria-label="Itens da Tabela 1"><thead><tr><th scope="col">Item / referência</th>{grades.map(grade=><th scope="col" key={grade}>Exigência grau {grade}</th>)}<th scope="col">Observado</th><th scope="col">Grau candidato</th><th scope="col">Pontos</th></tr></thead><tbody>{subject.items.map(item=><tr key={item.id}><th scope="row">{item.id}. {names[item.key]??item.key}<small>{item.reference_id}</small></th>{grades.map(grade=><td key={grade}>{item.requirement_by_grade?.[grade]??criteria[item.criteria?.[grade]??'']??(item.required_by_grade?.[grade]!=null?`${format(item.required_by_grade[grade])} dados`:'Sem exigência publicada')}</td>)}<td>{item.evaluation==='professional'?'Conferência profissional':observedText(item.observed)}</td><td>{item.candidate_grade??(item.evaluation==='professional'?'Conferência pendente':'Não atendido')}</td><td>{format(item.points)}</td></tr>)}</tbody></table></div>
    <p>Pontuação automática parcial: {subject.points}. Limite candidato automático: {subject.automatic_foundation_ceiling??'Sem grau sustentado'}. Grau de precisão: {subject.precision.grade??'Sem classificação'} · IC {format(subject.precision.confidence_level*100)}% · amplitude {format(subject.precision.relative_width,subject.precision.reason)}{subject.precision.relative_width==null?'':'%'} · {subject.precision.reference_id}</p>{subject.precision.reason&&<p>{subject.precision.reason}</p>}
    <h3>Fronteiras da projeção · grau candidato {projection.extrapolation_grade??'Não atendido'}</h3><div className="runtime-table-wrap"><table aria-label="Fronteiras da projeção"><thead><tr><th scope="col">Variável</th><th scope="col">Avaliando / amostra</th><th scope="col">Fronteira / estimativa</th><th scope="col">Variação %</th><th scope="col">Restrições</th></tr></thead><tbody>{projection.extrapolations.map(row=><tr key={row.variable}><th scope="row">{row.variable}</th><td>{format(row.value)} / [{format(row.sample_minimum)}; {format(row.sample_maximum)}]</td><td>{format(row.frontier_characteristic,row.unavailable_reason)} / {format(row.frontier_value,row.unavailable_reason)}</td><td>{format(row.value_variation_percent,row.unavailable_reason)}</td><td>{row.representation_restriction_met&&row.characteristic_limit_met?'Atendidas':'Não atendidas'} {row.unavailable_reason}</td></tr>)}</tbody></table></div><p>{projection.extrapolation_reason} Variação simultânea: {format(projection.simultaneous_value_variation_percent,projection.extrapolation_reason)}{projection.simultaneous_value_variation_percent==null?'':'%'}.</p>
    <details><summary>Comparação clássica e {text(field(evidence.robust_comparison,'estimator'))??'robusta'} · apoio estatístico</summary><RobustComparisonTables comparison={evidence.robust_comparison} /></details>
    <fieldset disabled={!props.editable||pending}><legend>Julgamento sobre esta execução e este avaliando</legend><p>Identifique o responsável técnico e o registro profissional nesta etapa. Cada registro cria uma decisão imutável; abrir o painel nunca copia conferências anteriores.</p>
      {previous&&<p><button type="button" onClick={copyPrevious}>Partir da conferência anterior</button> <small>{source?`Rascunho copiado da conferência ${source.id}; itens marcados "Rever" voltaram sem conclusão.`:`Copia textos, graus, conclusões e evidências ainda existentes da conferência selada ${previous.id} (${previous.document.recordedAt}).`}</small></p>}
      <h3>Itens da Tabela 1</h3><p>Justifique todo item não atendido ou abaixo do grau final; nos itens automáticos a justificativa não altera o grau candidato.</p>
      {subject.items.map(item=><div key={item.id}><h4>Item {item.id} · {names[item.key]??item.key}</h4>{origin(item.id)}
        {item.evaluation==='professional'&&<label>Grau do item {item.id}<select value={itemGrades[item.id]??''} onChange={e=>setItemGrades(current=>({...current,[item.id]:e.target.value}))}><option value="">Não atendido</option>{grades.map(grade=><option key={grade} value={grade}>{grade} · {item.requirement_by_grade?.[grade]??criteria[item.criteria?.[grade]??'']??item.criteria?.[grade]}</option>)}</select></label>}
        {item.id==='3'&&itemGrades['3']==='III'&&<p className={unidentified.length?'runtime-error':''}>{unidentified.length?`Grau III exige endereço, observação local e fotografias registrados na amostra. Pendentes: ${unidentified.map(row=>row.id).join(', ')}.`:'Endereço, observação local e fotografias lidos da amostra desta revisão para todos os elementos ativos.'}</p>}
        <label>Justificativa do item {item.id}{needsJustification(item)?' (obrigatória)':' (opcional)'}<textarea maxLength={4000} value={texts[item.id]??''} onChange={e=>setText(item.id,e.target.value)} /></label>{chooseFiles(item.id)}</div>)}
      <h3>Pressupostos e diagnósticos</h3><p>Testes executados no motor partem de seus fatos; a conclusão é sempre sua. Quando o teste estiver indisponível, registre o procedimento manual ou gráfico, as evidências examinadas e as limitações. Para autocorrelação, examine a série pré-ordenada no dossiê de diagnóstico.</p>
      {requirements&&<p>Requisitos congelados nesta execução ({requirements.contract.version}). A revisão não qualifica famílias estatísticas nem muda a elegibilidade de intervalos. Um ato rejeitado ou com obrigação pendente fica registrado sem grau e não abre a adoção.</p>}
      {diagnostics.map(([key,label])=>{const facts=props.diagnostics?.[key];const family=familyOf(key);return <div key={key}><h4>{label}</h4>{origin(key)}{family&&<FamilyRequirementNote family={family} />}
        {engineExecuted(key,facts)&&<p><small>Motor: estatística {format(numberOf(facts,'statistic'))} · valor-p {format(numberOf(facts,'p_value'))} · limiar {format(diagnosticThreshold(facts))} · status {diagnosticStatusLabel((facts as Record<string,unknown>).status)}</small></p>}
        <label>Procedimento de {label}<select value={procedures[key]??'manual'} onChange={e=>setProcedures(current=>({...current,[key]:e.target.value}))}>{allowedProcedures(key).map(value=><option key={value} value={value}>{procedureLabels[value]}</option>)}</select></label>
        <label>Conclusão de {label}<select value={conclusions[key]??''} onChange={e=>setConclusions(current=>({...current,[key]:e.target.value}))}><option value="">{family&&!family.required?'Sem conferência (facultativa)':'Escolha a conclusão'}</option><option value="accepted">Aceito após análise</option><option value="accepted_with_limitations">Aceito com limitações registradas</option><option value="rejected">{requirements?'Rejeitado — ato negativo registrado sem grau':'Rejeitado — corrigir execução'}</option><option value="not_applicable">Não aplicável — fundamentar explicitamente</option></select></label>
        <label>Análise de {label}<textarea maxLength={4000} value={texts[key]??''} onChange={e=>setText(key,e.target.value)} /></label>{chooseFiles(key)}</div>;})}
      {subject.precision.state!=='classified'&&<label>Justificativa da precisão<textarea maxLength={4000} value={precisionReason} onChange={e=>setPrecisionReason(e.target.value)} /></label>}
      {props.transformed&&<><label>Estimando sob Y transformado<textarea maxLength={4000} value={estimand} onChange={e=>setEstimand(e.target.value)} /></label><label>Limitações da retransformação<textarea maxLength={4000} value={limitations} onChange={e=>setLimitations(e.target.value)} /></label><p>A inversão da função não assegura média condicional sem viés; estimadores não implementados permanecem recusados.</p></>}
      <label>Grau final de fundamentação<select value={finalGrade} onChange={e=>setFinalGrade(e.target.value)}><option value="">Sem grau — justificar itens não atendidos</option>{grades.map(grade=><option key={grade}>{grade}</option>)}</select></label>
      {finalGrade==='III'&&<><p>Grau III também exige os quatro requisitos de 9.2.1.1, com prova na montagem e na adoção.</p>{additional.map(([key,label])=><div key={key}><label>{label}<textarea maxLength={4000} value={texts[key]??''} onChange={e=>setText(key,e.target.value)} /></label>{chooseFiles(key)}</div>)}</>}
      <label>Justificativa do enquadramento<textarea maxLength={4000} value={reason} onChange={e=>setReason(e.target.value)} /></label><button onClick={()=>void record()} disabled={pending}>{pending?'Registrando…':'Registrar enquadramento profissional'}</button>
    </fieldset>{error&&<p role="alert" className="runtime-error">{error}</p>}
  </section>;
}

function numberOf(value:unknown,key:string){const read=field(value,key);return typeof read==='number'?read:null;}
