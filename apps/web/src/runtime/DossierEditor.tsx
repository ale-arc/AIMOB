import {useState} from 'react';
import type {RuntimeDocument,RuntimeEvidence,RuntimeStatement,RuntimeSubjectDossier} from '@aimob/contracts';
import {CharacterizationGuide} from './CharacterizationGuide';
import {InspectionFields} from './InspectionFields';
import {ParadigmFields} from './ParadigmFields';

type StatementKey='marketDiagnosis'|'sharedAssumptions'|'sharedLimitations';
type Props={document:RuntimeDocument;revision:number;editable:boolean;savedEvidenceIds:string[];onChange:(patch:Partial<RuntimeDocument>,remove?:StatementKey|'requester')=>void;
  onUpload:(subjects:string[],origin:string,file:File)=>Promise<RuntimeEvidence>;onDownload:(evidence:RuntimeEvidence,subject:string)=>Promise<void>};
const emptyDossier=():RuntimeSubjectDossier=>({characterization:{address:'',registration:'',documentaryDescription:'',physicalDescription:'',occupation:''},assumptions:'',limitations:''});
/** Sets an optional dossier block, removing the key when the block is withdrawn. */
function withBlock<K extends 'inspection'|'paradigm'>(dossier:RuntimeSubjectDossier,key:K,value:RuntimeSubjectDossier[K]):RuntimeSubjectDossier {
  const next={...dossier};
  if(value===undefined)delete next[key];else next[key]=value;
  return next;
}

function Applicability({subjects,selected,disabled,onChange}:{subjects:RuntimeDocument['subjects'];selected:readonly string[];disabled:boolean;onChange:(ids:string[])=>void}) {
  return <fieldset><legend>Avaliandos aos quais se aplica</legend>{subjects.map(subject=><label className="runtime-checkbox" key={subject.id}>
    <input type="checkbox" disabled={disabled} checked={selected.includes(subject.id)} onChange={e=>onChange(e.target.checked?[...selected,subject.id]:selected.filter(id=>id!==subject.id))} />{subject.designation}</label>)}</fieldset>;
}
function StatementFields({label,value,subjects,disabled,onChange}:{label:string;value:RuntimeStatement|undefined;subjects:RuntimeDocument['subjects'];disabled:boolean;onChange:(value:RuntimeStatement|undefined)=>void}) {
  return <fieldset><legend>{label}</legend><label>{label}<textarea disabled={disabled} value={value?.text??''} onChange={e=>onChange(e.target.value?{...value,text:e.target.value,subjectIds:value?.subjectIds??[]}:undefined)} /></label>
    {value&&<Applicability subjects={subjects} selected={value.subjectIds} disabled={disabled} onChange={subjectIds=>onChange({...value,subjectIds})} />}
    {!value&&<p className="runtime-notice">Pendência: conteúdo não informado.</p>}{value?.recordedAt&&<small>Registrado em: {value.recordedAt}{value.authorId?` · ${value.authorId}`:''}</small>}</fieldset>;
}

export function DossierEditor({document,revision,editable,savedEvidenceIds,onChange,onUpload,onDownload}:Props) {
  const [uploadSubjects,setUploadSubjects]=useState<string[]>([]);
  const [origin,setOrigin]=useState('');const [file,setFile]=useState<File>();const [busy,setBusy]=useState(false);const [error,setError]=useState('');
  const evidence=document.evidence??[];
  function changeStatement(key:StatementKey,value:RuntimeStatement|undefined){if(value)onChange({[key]:value});else onChange({},key);}
  function updateSubject(index:number,dossier:RuntimeSubjectDossier) { const subjects=[...document.subjects];const subject=subjects[index];if(subject){subjects[index]={...subject,dossier};onChange({subjects});} }
  async function upload(){if(!file)return;setBusy(true);setError('');try{const reference=await onUpload(uploadSubjects,origin,file);onChange({evidence:[...evidence,reference]});setFile(undefined);}catch(e){setError(e instanceof Error?e.message:'Falha ao anexar evidência.');}finally{setBusy(false);}}
  return <section className="runtime-card"><h2>Dossiê técnico</h2><p>Informações e evidências acompanham a revisão confirmada. A autoria é registrada ao confirmar alterações.</p>
    <fieldset><legend>Solicitante real</legend>{(['name','identification','contact'] as const).map((key,index)=><label key={key}>{['Nome do solicitante','Identificação do solicitante','Contato do solicitante'][index]}
      <input disabled={!editable} value={document.requester?.[key]??''} onChange={e=>onChange({requester:{name:'',identification:'',contact:'',...document.requester,[key]:e.target.value}})} /></label>)}
      {document.requester&&<button disabled={!editable} onClick={()=>onChange({},'requester')}>Remover solicitante desta revisão</button>}
      {!document.requester&&<p className="runtime-notice">Pendência: solicitante não informado.</p>}</fieldset>
    <StatementFields label="Diagnóstico de mercado profissional" value={document.marketDiagnosis} subjects={document.subjects} disabled={!editable} onChange={value=>changeStatement('marketDiagnosis',value)} />
    <StatementFields label="Pressupostos compartilhados" value={document.sharedAssumptions} subjects={document.subjects} disabled={!editable} onChange={value=>changeStatement('sharedAssumptions',value)} />
    <StatementFields label="Condições limitantes compartilhadas" value={document.sharedLimitations} subjects={document.subjects} disabled={!editable} onChange={value=>changeStatement('sharedLimitations',value)} />
    {document.subjects.map((subject,index)=>{
      const dossier=subject.dossier??emptyDossier();const inspection=dossier.inspection;
      const files=evidence.filter(item=>item.subjectIds.includes(subject.id));
      return <fieldset key={subject.id}><legend>{subject.designation} · caracterização e vistoria</legend><small>{subject.id}</small>
        <div className="runtime-form-grid">{(['address','registration','documentaryDescription','physicalDescription','occupation'] as const).map((key,field)=><label key={key}>{['Endereço','Registro/matrícula','Caracterização documental','Caracterização física','Ocupação'][field]}<textarea disabled={!editable} value={dossier.characterization[key]} onChange={e=>updateSubject(index,{...dossier,characterization:{...dossier.characterization,[key]:e.target.value}})} /></label>)}</div>
        <CharacterizationGuide characterization={dossier.characterization} variables={document.variables} editable={editable} onChange={characterization=>updateSubject(index,{...dossier,characterization})} />
        <label>Pressupostos do avaliando<textarea disabled={!editable} value={dossier.assumptions} onChange={e=>updateSubject(index,{...dossier,assumptions:e.target.value})} /></label>
        <label>Condições limitantes do avaliando<textarea disabled={!editable} value={dossier.limitations} onChange={e=>updateSubject(index,{...dossier,limitations:e.target.value})} /></label>
        <InspectionFields inspection={inspection} files={files} editable={editable} onChange={next=>updateSubject(index,withBlock(dossier,'inspection',next))} />
        <ParadigmFields paradigm={dossier.paradigm} variables={document.variables} inspectionNotPerformed={inspection?.status==='not_performed'} editable={editable} onChange={next=>updateSubject(index,withBlock(dossier,'paradigm',next))} />
        <h3>Documentos e fotos do avaliando</h3>{files.map(item=><div key={item.id}><strong>{item.originalName}</strong><p>Origem: {item.origin} · SHA-256: {item.artifact.sha256}</p><small>Vínculo criado para revisão {item.createdRevision} · {item.recordedAt}</small>
          <button disabled={busy||!savedEvidenceIds.includes(item.id)} onClick={()=>{setError('');void onDownload(item,subject.id).catch(e=>setError(e instanceof Error?e.message:'Falha ao abrir evidência.'));}}>Abrir {item.originalName}</button>
          {!savedEvidenceIds.includes(item.id)&&<p>Confirme as alterações para vincular esta evidência à revisão.</p>}</div>)}{!files.length&&<p className="runtime-notice">Pendência: nenhuma evidência vinculada.</p>}
        {dossier.recordedAt&&<small>Dossiê registrado em {dossier.recordedAt}{dossier.authorId?` · ${dossier.authorId}`:''}</small>}
      </fieldset>;
    })}
    <fieldset><legend>Anexar documento ou foto</legend><p>PDF, PNG ou JPEG até 19 MB. Salve novos avaliandos antes de anexar arquivos a eles.</p>
      <Applicability subjects={document.subjects} selected={uploadSubjects} disabled={!editable||busy} onChange={setUploadSubjects} />
      <label>Origem da evidência<input disabled={!editable||busy} value={origin} onChange={e=>setOrigin(e.target.value)} /></label>
      <label>Arquivo de evidência<input type="file" accept="application/pdf,image/png,image/jpeg" disabled={!editable||busy} onChange={e=>setFile(e.target.files?.[0])} /></label>
      <button disabled={!editable||busy||!file||!origin.trim()||!uploadSubjects.length} onClick={()=>void upload()}>{busy?'Anexando…':'Preparar vínculo da evidência'}</button><small>Revisão confirmada: {revision}</small>
    </fieldset>{error&&<p role="alert" className="runtime-error">{error}</p>}
  </section>;
}
