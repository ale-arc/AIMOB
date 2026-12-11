// Recálculo da árvore de assurance em TypeScript, o segundo runtime do `assurance/README.md`. O
// primeiro é o Rust (`crates/aimob-engine/tests/assurance_manifest.rs`); os dois aplicam as mesmas
// regras e devolvem as mesmas mensagens, para uma divergência entre eles aparecer como diferença de
// texto e não de semântica.
import {createHash} from 'node:crypto';
import {readFileSync} from 'node:fs';
import {join} from 'node:path';

type Json=null|boolean|number|string|Json[]|{[key:string]:Json};
type Entry={kind:string;path:string;documentHash:string;supersedes:string|null;supersededBy:string|null};

// Campo que sela cada documento: o hash cobre o documento inteiro menos ele.
const sealFields=['contractHash','documentHash','policyHash'] as const;
// Pastas da árvore: uma `ref` que começa por uma delas aponta para uma entrada do manifesto.
const entryFolders=['contracts/','golden/','invariants/','policies/'];

const byUtf8=(left:string,right:string)=>Buffer.compare(Buffer.from(left),Buffer.from(right));

/** JSON canônico `utf8-ordinal-json-v1`: compacto, chaves em ordem de bytes UTF-8. */
export function canonicalJson(value:Json):string{
  if(Array.isArray(value)) return `[${value.map(canonicalJson).join(',')}]`;
  if(value!==null&&typeof value==='object'){
    return `{${Object.keys(value).sort(byUtf8).map(key=>`${JSON.stringify(key)}:${canonicalJson(value[key]!)}`).join(',')}}`;
  }
  if(typeof value==='number'&&!Number.isFinite(value)) throw new Error('JSON canônico aceita só números finitos');
  return JSON.stringify(value);
}

export function sealField(document:Record<string,unknown>):string|undefined{
  const present=sealFields.filter(field=>field in document);
  return present.length===1?present[0]:undefined;
}

/** SHA-256 do JSON canônico do documento sem o seu campo de selo. */
export function assuranceDocumentHash(document:Record<string,unknown>):string{
  const field=sealField(document);
  const unsealed=Object.fromEntries(Object.entries(document).filter(([key])=>key!==field)) as Json;
  return createHash('sha256').update(canonicalJson(unsealed)).digest('hex');
}

function references(document:Json,entries:Record<string,Entry>,errors:string[],key:string){
  const byPath=new Map(Object.values(entries).map(entry=>[entry.path,entry]));
  const check=(target:string,entry:Entry|undefined,hash:unknown)=>{
    if(!entry) errors.push(`${key}: referência ${target} não é entrada do manifesto`);
    else if(entry.documentHash!==hash) errors.push(`${key}: referência ${target} com hash divergente do manifesto`);
  };
  const walk=(value:Json)=>{
    if(Array.isArray(value)){value.forEach(walk);return;}
    if(value===null||typeof value!=='object') return;
    const {ref,hash,policyId,policyVersion,policyHash}=value;
    if(typeof ref==='string'&&entryFolders.some(folder=>ref.startsWith(folder))) check(ref,byPath.get(ref),hash);
    if(typeof policyId==='string'&&typeof policyVersion==='string'&&policyHash!==undefined){
      const target=`${policyId}@${policyVersion}`;
      check(target,entries[target],policyHash);
    }
    Object.values(value).forEach(walk);
  };
  walk(document);
}

function lineage(key:string,entry:Entry,entries:Record<string,Entry>,errors:string[]){
  for(const [field,inverse] of [['supersedes','supersededBy'],['supersededBy','supersedes']] as const){
    const target=entry[field];
    if(target===null) continue;
    if(!entries[target]) errors.push(`${key}: ${field} ${target} não é entrada do manifesto`);
    else if(entries[target][inverse]!==key) errors.push(`${key}: ${field} ${target} sem ${inverse} recíproco`);
  }
}

/**
 * Recalcula o hash canônico de cada entrada do manifesto e confere contra o selo do arquivo e o
 * registro, e confere as referências entre entradas e a supersessão. Devolve os defeitos; vazio é
 * árvore íntegra.
 */
export function verifyAssuranceTree(root:string):string[]{
  const manifest=JSON.parse(readFileSync(join(root,'manifest.json'),'utf8')) as {entries:Record<string,Entry>};
  const entries=manifest.entries;
  const errors:string[]=[];
  for(const [key,entry] of Object.entries(entries)){
    lineage(key,entry,entries,errors);
    let document:Record<string,unknown>;
    try{document=JSON.parse(readFileSync(join(root,entry.path),'utf8')) as Record<string,unknown>;}
    catch{errors.push(`${key}: hash não recalculável, ${entry.path} ausente ou não é JSON`);continue;}
    const field=sealField(document);
    if(!field){errors.push(`${key}: hash sem campo de selo único em ${entry.path}`);continue;}
    const hash=assuranceDocumentHash(document);
    if(document[field]!==hash) errors.push(`${key}: hash recalculado ${hash} difere do ${field} do arquivo`);
    if(entry.documentHash!==hash) errors.push(`${key}: hash recalculado ${hash} difere do documentHash do manifesto`);
    const {[field]:_seal,...unsealed}=document;
    references(unsealed as Json,entries,errors,key);
    const parent=document['extends'];
    if(typeof parent==='string'&&!Object.keys(entries).some(other=>other.startsWith(`${parent}@`))){
      errors.push(`${key}: extends ${parent} não é entrada do manifesto`);
    }
  }
  return errors;
}
