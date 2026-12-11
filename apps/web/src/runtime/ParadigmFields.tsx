import type {RuntimeParadigm} from '@aimob/contracts';

type Variable={key:string;label:string};
type Agreement=NonNullable<RuntimeParadigm['agreement']>;
type Props={paradigm:RuntimeParadigm|undefined;variables:readonly Variable[];inspectionNotPerformed:boolean;editable:boolean;onChange:(paradigm:RuntimeParadigm|undefined)=>void};

const emptyAgreement:Agreement={party:'',agreedAt:'',terms:''};

/** Keeps the agreement only while one of its fields carries content, so "not recorded" stays a pending item. */
function withAgreement(paradigm:RuntimeParadigm,agreement:Agreement):RuntimeParadigm {
  const rest={...paradigm};delete rest.agreement;
  return agreement.party||agreement.agreedAt||agreement.terms?{...rest,agreement}:rest;
}

function withHypothesis(paradigm:RuntimeParadigm,variableKey:string,hypothesis:string):RuntimeParadigm {
  const others=(paradigm.hypotheses??[]).filter(item=>item.variableKey!==variableKey);
  const hypotheses=hypothesis?[...others,{variableKey,hypothesis}]:others;
  const rest={...paradigm};delete rest.hypotheses;
  return hypotheses.length?{...rest,hypotheses}:rest;
}

export function ParadigmFields({paradigm,variables,inspectionNotPerformed,editable,onChange}:Props) {
  const disabled=!editable;
  const agreement=paradigm?.agreement??emptyAgreement;
  return <fieldset><legend>Situação paradigma</legend>
    <label className="runtime-checkbox"><input type="checkbox" disabled={disabled} checked={Boolean(paradigm)} onChange={e=>onChange(e.target.checked?{kind:'hypothetical',justification:''}:undefined)} />Declarar situação paradigma para este avaliando</label>
    {!paradigm&&inspectionNotPerformed&&<p className="runtime-notice">Pendência: vistoria não realizada sem situação paradigma declarada.</p>}
    {paradigm&&<>
      <label>Tipo da situação paradigma<select disabled={disabled} value={paradigm.kind} onChange={e=>onChange({...paradigm,kind:e.target.value==='virtual'?'virtual':'hypothetical'})}>
        <option value="hypothetical">Hipotética</option><option value="virtual">Virtual</option></select></label>
      <label>Justificativa profissional da situação paradigma<textarea disabled={disabled} value={paradigm.justification} onChange={e=>onChange({...paradigm,justification:e.target.value})} /></label>
      <fieldset><legend>Hipóteses por variável</legend>{variables.map(variable=><label key={variable.key}>Hipótese para {variable.label}
        <textarea disabled={disabled} value={paradigm.hypotheses?.find(item=>item.variableKey===variable.key)?.hypothesis??''} onChange={e=>onChange(withHypothesis(paradigm,variable.key,e.target.value))} /></label>)}</fieldset>
      <fieldset><legend>Acordo com o contratante</legend>
        <label>Parte contratante do acordo<input disabled={disabled} value={agreement.party} onChange={e=>onChange(withAgreement(paradigm,{...agreement,party:e.target.value}))} /></label>
        <label>Data do acordo<input type="date" disabled={disabled} value={agreement.agreedAt} onChange={e=>onChange(withAgreement(paradigm,{...agreement,agreedAt:e.target.value}))} /></label>
        <label>Termos do acordo<textarea disabled={disabled} value={agreement.terms} onChange={e=>onChange(withAgreement(paradigm,{...agreement,terms:e.target.value}))} /></label>
        {!paradigm.agreement&&<p className="runtime-notice">Pendência: acordo da situação paradigma não registrado.</p>}</fieldset>
    </>}</fieldset>;
}
