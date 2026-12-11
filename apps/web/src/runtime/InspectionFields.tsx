import type {InspectionAccessMode,RuntimeEvidence,RuntimeInspection} from '@aimob/contracts';

type Performed=Extract<RuntimeInspection,{status:'performed'}>;
type Scope=NonNullable<Performed['scope']>;
type Inspector=NonNullable<Performed['inspector']>;
type Props={inspection:RuntimeInspection|undefined;files:readonly RuntimeEvidence[];editable:boolean;onChange:(inspection:RuntimeInspection|undefined)=>void};

const accessLabels:Record<InspectionAccessMode,string>={exterior:'Exterior do imóvel',common_areas:'Áreas comuns',other_unit:'Outra unidade do mesmo empreendimento',provided_interior_description:'Descrição interna fornecida por terceiro'};

/** Each status starts from blank findings: switching never turns a refusal into visit findings. */
function inspectionFor(status:string,responsible:string):RuntimeInspection|undefined {
  const blank={responsible,reason:'',limitations:'',evidenceIds:[]};
  if(status==='performed')return {...blank,status:'performed',performedAt:'',scope:{kind:'full'},inspector:{responsibleTechnician:true}};
  if(status==='not_performed')return {...blank,status:'not_performed'};
  return undefined;
}

function ScopeFields({scope,disabled,onChange}:{scope:Scope|undefined;disabled:boolean;onChange:(scope:Scope)=>void}) {
  const access=scope?.access??[];
  return <fieldset><legend>Modalidade da vistoria</legend>
    <label>Escopo da vistoria<select disabled={disabled} value={scope?.kind??''} onChange={e=>onChange(e.target.value==='partial'?{kind:'partial',access:[],interiorJustification:'',alternativeSources:''}:{kind:'full'})}>
      {!scope&&<option value="">Não informado</option>}<option value="full">Completa</option><option value="partial">Parcial</option></select></label>
    {scope?.kind==='partial'&&<>
      <fieldset><legend>Formas de acesso</legend>{(Object.keys(accessLabels) as InspectionAccessMode[]).map(mode=><label className="runtime-checkbox" key={mode}>
        <input type="checkbox" disabled={disabled} checked={access.includes(mode)} onChange={e=>onChange({...scope,access:e.target.checked?[...access,mode]:access.filter(item=>item!==mode)})} />{accessLabels[mode]}</label>)}
        {!access.length&&<p className="runtime-notice">Vistoria parcial exige ao menos uma forma de acesso.</p>}</fieldset>
      <label>Justificativa da falta de acesso interno<textarea disabled={disabled} value={scope.interiorJustification??''} onChange={e=>onChange({...scope,interiorJustification:e.target.value})} /></label>
      <label>Fontes alternativas usadas<textarea disabled={disabled} value={scope.alternativeSources??''} onChange={e=>onChange({...scope,alternativeSources:e.target.value})} /></label>
    </>}</fieldset>;
}

function InspectorFields({inspector,disabled,onChange}:{inspector:Inspector|undefined;disabled:boolean;onChange:(inspector:Inspector)=>void}) {
  const technician=inspector?.responsibleTechnician??true;
  return <fieldset><legend>Quem vistoriou</legend>
    <label className="runtime-checkbox"><input type="checkbox" disabled={disabled} checked={technician} onChange={e=>onChange(e.target.checked?{responsibleTechnician:true}:{responsibleTechnician:false,name:'',registration:''})} />Vistoria feita pelo responsável técnico do laudo</label>
    {!technician&&<><label>Nome de quem vistoriou<input disabled={disabled} value={inspector?.name??''} onChange={e=>onChange({...inspector,responsibleTechnician:false,name:e.target.value})} /></label>
      <label>Registro profissional de quem vistoriou<input disabled={disabled} value={inspector?.registration??''} onChange={e=>onChange({...inspector,responsibleTechnician:false,registration:e.target.value})} /></label></>}
  </fieldset>;
}

export function InspectionFields({inspection,files,editable,onChange}:Props) {
  const disabled=!editable;
  return <>
    <label>Situação da vistoria<select disabled={disabled} value={inspection?.status??''} onChange={e=>onChange(inspectionFor(e.target.value,inspection?.responsible??''))}>
      <option value="">Não registrada (pendência)</option><option value="performed">Realizada</option><option value="not_performed">Não realizada</option></select></label>
    {inspection&&<><label>Responsável pelo registro da vistoria<input disabled={disabled} value={inspection.responsible} onChange={e=>onChange({...inspection,responsible:e.target.value})} /></label>
      {inspection.status==='performed'&&<><label>Data efetiva da vistoria<input type="date" disabled={disabled} value={inspection.performedAt} onChange={e=>onChange({...inspection,performedAt:e.target.value})} /></label>
        <ScopeFields scope={inspection.scope} disabled={disabled} onChange={scope=>onChange({...inspection,scope})} />
        <InspectorFields inspector={inspection.inspector} disabled={disabled} onChange={inspector=>onChange({...inspection,inspector})} /></>}
      <label>Motivo ou observações da vistoria<textarea disabled={disabled} value={inspection.reason} onChange={e=>onChange({...inspection,reason:e.target.value})} /></label>
      <label>Limitações da vistoria<textarea disabled={disabled} value={inspection.limitations} onChange={e=>onChange({...inspection,limitations:e.target.value})} /></label>
      <fieldset><legend>Evidências da vistoria</legend>{files.map(item=><label className="runtime-checkbox" key={item.id}><input type="checkbox" disabled={disabled} checked={inspection.evidenceIds.includes(item.id)} onChange={e=>onChange({...inspection,evidenceIds:e.target.checked?[...inspection.evidenceIds,item.id]:inspection.evidenceIds.filter(id=>id!==item.id)})} />{item.originalName}</label>)}{!files.length&&<p>Pendência: anexe evidências para este avaliando.</p>}</fieldset></>}
    {!inspection&&<p className="runtime-notice">Pendência: vistoria não registrada.</p>}
  </>;
}
