import {guideSections,valueOrigins} from '@aimob/contracts';
import type {GuideSection,RuntimeCharacterization,ValueOrigin} from '@aimob/contracts';

type Variable={key:string;label:string};
type Entry={text?:string;notApplicableReason?:string};
type Props={characterization:RuntimeCharacterization;variables:readonly Variable[];editable:boolean;onChange:(characterization:RuntimeCharacterization)=>void};

const sectionLabels:Record<GuideSection,string>={region:'Região',land:'Terreno',improvements:'Edificações e benfeitorias',legislation:'Legislação e restrições',
  undocumented_improvements:'Benfeitorias não documentadas',value_affecting_studies:'Estudos ou projetos que afetem o valor',efficient_use:'Aproveitamento eficiente'};
const originLabels:Record<ValueOrigin,string>={inspection:'Observado na vistoria',document:'Documento',requester:'Informado pelo contratante',paradigm_hypothesis:'Hipótese do paradigma'};

function filled(entry:Entry|undefined) {
  return Boolean(entry?.text?.trim()||entry?.notApplicableReason?.trim());
}

/** Drops empty entries and maps, so an untouched dossier serializes as it did before the guide existed. */
function withEntry(characterization:RuntimeCharacterization,section:GuideSection,entry:Entry):RuntimeCharacterization {
  const sections:Partial<Record<GuideSection,Entry>>={...characterization.sections};
  if(entry.text===undefined&&entry.notApplicableReason===undefined)delete sections[section];else sections[section]=entry;
  const rest={...characterization};delete rest.sections;
  return Object.keys(sections).length?{...rest,sections}:rest;
}

function withOrigin(characterization:RuntimeCharacterization,key:string,origin:string):RuntimeCharacterization {
  const origins:Record<string,ValueOrigin>={...characterization.valueOrigins};
  const known=valueOrigins.find(item=>item===origin);
  if(known)origins[key]=known;else delete origins[key];
  const rest={...characterization};delete rest.valueOrigins;
  return Object.keys(origins).length?{...rest,valueOrigins:origins}:rest;
}

export function CharacterizationGuide({characterization,variables,editable,onChange}:Props) {
  const disabled=!editable;
  return <>
    <fieldset><legend>Roteiro de caracterização</legend>{guideSections.map(section=>{
      const entry=characterization.sections?.[section];const label=sectionLabels[section];
      const notApplicable=entry?.notApplicableReason!==undefined;
      return <div key={section}>
        <label className="runtime-checkbox"><input type="checkbox" disabled={disabled} checked={notApplicable} onChange={e=>onChange(withEntry(characterization,section,e.target.checked?{notApplicableReason:''}:{}))} />Não se aplica: {label}</label>
        {notApplicable
          ?<label>Motivo de não se aplicar: {label}<textarea disabled={disabled} value={entry?.notApplicableReason??''} onChange={e=>onChange(withEntry(characterization,section,{notApplicableReason:e.target.value}))} /></label>
          :<label>{label}<textarea disabled={disabled} value={entry?.text??''} onChange={e=>onChange(withEntry(characterization,section,e.target.value?{text:e.target.value}:{}))} /></label>}
        {!filled(entry)&&<p className="runtime-notice">Pendência: caracterização incompleta: {label.toLowerCase()}.</p>}
      </div>;
    })}</fieldset>
    <fieldset><legend>Origem dos valores do avaliando</legend>{variables.map(variable=><label key={variable.key}>Origem do valor: {variable.label}
      <select disabled={disabled} value={characterization.valueOrigins?.[variable.key]??''} onChange={e=>onChange(withOrigin(characterization,variable.key,e.target.value))}>
        <option value="">Não registrada</option>{valueOrigins.map(origin=><option key={origin} value={origin}>{originLabels[origin]}</option>)}</select></label>)}</fieldset>
  </>;
}
