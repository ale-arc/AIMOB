import type {RuntimeColumnMapping,RuntimeDocument,RuntimeImportMappingProfile,RuntimeImportTarget} from '@aimob/contracts';
import {normalized} from './workbook';

/** Destino codificado para o seletor; texto vazio é destino pendente. */
export type ColumnDraft={target:string;unit:string;hint:string};
export type SuggestionSource='profile'|'auto';
export type MappingDraft={columns:Record<string,ColumnDraft>;source:SuggestionSource;signature:string|null;stateEncoding:'canonical'|'asterisk'};

const METADATA=[['source','Fonte'],['collectedAt','Data de coleta'],['dataNature','Natureza do dado'],['address','Endereço do elemento']] as const;
type MetadataField=typeof METADATA[number][0];

export function encodeTarget(target:RuntimeImportTarget):string {
  if(target.kind==='variable')return `variable:${target.key}`;
  if(target.kind==='metadata')return `metadata:${target.field}`;
  return target.kind;
}
export function decodeTarget(value:string):RuntimeImportTarget|null {
  const [kind,detail='']=value.split(/:(.*)/s);
  if(kind==='variable'&&detail)return {kind,key:detail};
  if(kind==='metadata'&&METADATA.some(([field])=>field===detail))return {kind,field:detail as MetadataField};
  if(kind==='id'||kind==='state'||kind==='justification'||kind==='ignore')return {kind};
  return null;
}

const importable=(document:RuntimeDocument)=>[document.dependent,...document.variables].filter(variable=>!variable.derivation);
const numericVariable=(document:RuntimeDocument,target:string)=>{
  const decoded=decodeTarget(target);
  return decoded?.kind==='variable'?importable(document).find(variable=>variable.key===decoded.key&&variable.representation!=='text'):undefined;
};

export function targetOptions(document:RuntimeDocument):{value:string;label:string}[] {
  return [
    {value:'id',label:'Identificador do elemento'},
    ...importable(document).map(variable=>({value:`variable:${variable.key}`,label:`Variável ${variable.representation==='text'?'textual':'numérica'}: ${variable.label} (${variable.key})`})),
    {value:'state',label:'Estado (ativo/excluído)'},
    {value:'justification',label:'Justificativa original'},
    ...METADATA.map(([field,label])=>({value:`metadata:${field}`,label:`Metadado: ${label}`})),
    {value:'ignore',label:'Ignorar coluna'},
  ];
}

/** Destino é variável numérica: a coluna declara unidade. */
export const isNumericTarget=(document:RuntimeDocument,target:string)=>Boolean(numericVariable(document,target));
/** Unidade da variável numérica do destino; vazio para os demais destinos. */
export const defaultUnit=(document:RuntimeDocument,target:string)=>numericVariable(document,target)?.unit??'';

const withoutUnit=(header:string)=>header.replace(/\([^()]*\)\s*$/,'');

function automatic(header:string,document:RuntimeDocument):string {
  const name=normalized(withoutUnit(header));
  if(['id','identificador','dado','elemento'].includes(name))return 'id';
  if(['excluded','estado','status'].includes(name))return 'state';
  if(['justification','justificativa','motivo'].includes(name))return 'justification';
  const variable=importable(document).find(candidate=>normalized(candidate.key)===name||normalized(candidate.label)===name);
  if(variable)return `variable:${variable.key}`;
  const metadata=METADATA.find(([field,label])=>normalized(field)===name||normalized(label)===name||(field==='source'&&name==='fonte'));
  return metadata?`metadata:${metadata[0]}`:'';
}

/**
 * Sugestão inicial: o mapeamento memorizado para estes cabeçalhos, senão o casamento por chave
 * ou rótulo. Destino que não existe no caso fica pendente.
 * Toda sugestão só vale depois de confirmada pelo avaliador.
 */
export function suggestMapping(headers:readonly string[],document:RuntimeDocument,profile:RuntimeImportMappingProfile|null):MappingDraft {
  const options=new Set(targetOptions(document).map(option=>option.value));
  const remembered=new Map(profile?.columns.map(entry=>[normalized(entry.column),entry])??[]);
  const columns:Record<string,ColumnDraft>={};
  for(const header of headers){
    const entry=remembered.get(normalized(header));
    let target=entry?encodeTarget(entry.target):automatic(header,document);
    if(!options.has(target))target='';
    const unit=entry?.unit??defaultUnit(document,target);
    const missing=entry&&!target?`Destino memorizado indisponível neste caso: ${encodeTarget(entry.target)}.`:'';
    columns[header]={target,unit:numericVariable(document,target)?unit:'',hint:missing};
  }
  return {columns,source:profile?'profile':'auto',signature:profile?.signature??null,
    stateEncoding:profile?.stateEncoding??'canonical'};
}

/** Colunas do mapeamento confirmado, ou `null` enquanto houver destino pendente. */
export function mappingColumns(headers:readonly string[],draft:MappingDraft,document:RuntimeDocument):RuntimeColumnMapping[]|null {
  const columns:RuntimeColumnMapping[]=[];
  for(const header of headers){
    const entry=draft.columns[header];const target=entry&&decodeTarget(entry.target);
    if(!entry||!target)return null;
    columns.push(numericVariable(document,entry.target)?{column:header,target,unit:entry.unit.trim()||defaultUnit(document,entry.target)}:{column:header,target});
  }
  return columns;
}
