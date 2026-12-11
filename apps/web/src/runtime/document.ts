import type {RuntimeDocument} from '@aimob/contracts';

export function newDocument(demo=false):RuntimeDocument {
  const values=[6000,6337,6674,6600,6937,7274];
  return {
    title:demo?'Avaliação demonstrativa':'Nova avaliação',purpose:'Determinação de valor de mercado',objective:'Avaliação de imóvel urbano',
    baseDate:new Intl.DateTimeFormat('en-CA',{timeZone:'America/Sao_Paulo'}).format(new Date()),
    dependent:{key:'unit_price',label:'Valor unitário',unit:'R$/m²',representation:'quantitative'},
    variables:[{key:'area',label:'Área',unit:'m²',representation:'quantitative'}],
    subjects:[{id:crypto.randomUUID(),designation:'Imóvel avaliando',values:demo?{area:72}:{}}],
    sample:demo?values.map((value,index)=>({id:`E-${index+1}`,values:{area:60+index*5,unit_price:value},excluded:false,justification:'',source:'Conjunto demonstrativo'})):[],
    independentVariables:['area'],transformations:{area:'identity'},dependentTransformation:'identity',confidenceLevel:0.8,factors:null,
  };
}
/** Alteração parcial do documento; campo opcional com `undefined` sai do documento. */
export type DocumentPatch={-readonly [K in keyof RuntimeDocument]?:RuntimeDocument[K]|undefined};
export function applyPatch(document:RuntimeDocument,patch:DocumentPatch):RuntimeDocument {
  const next:Record<string,unknown>={...document,...patch};
  for(const [key,value] of Object.entries(patch))if(value===undefined)delete next[key];
  return next as RuntimeDocument;
}
/**
 * Grava o texto de um campo numérico. Campo vazio deixa a chave ausente, que é como
 * o documento e o núcleo representam valor não lançado (Number('') seria 0).
 */
export function withValue(values:Record<string,number>,key:string,text:string):Record<string,number> {
  const value=Number(text);if(text.trim()&&Number.isFinite(value))return {...values,[key]:value};
  return Object.fromEntries(Object.entries(values).filter(([entry])=>entry!==key));
}
/** Grava o texto de uma variável de texto; texto vazio deixa a chave ausente. */
export function withText(values:Record<string,string>|undefined,key:string,text:string):Record<string,string> {
  const rest=Object.fromEntries(Object.entries(values??{}).filter(([entry])=>entry!==key));
  return text.trim()?{...rest,[key]:text}:rest;
}
