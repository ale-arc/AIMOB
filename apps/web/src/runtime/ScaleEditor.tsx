import type {RuntimeDocument} from '@aimob/contracts';
type Scale=NonNullable<RuntimeDocument['dependent']['scale']>;
export function ScaleEditor({scale,disabled,onChange}:{scale:Scale|undefined;disabled:boolean;onChange:(scale:Scale|undefined)=>void}) {
  const current=scale??{description:'',criteria:'',source:'',codes:[]};
  return <fieldset><legend>Critérios e escala qualitativa</legend>{(['description','criteria','source'] as const).map((key,index)=><label key={key}>{['Descrição da escala','Critérios de classificação','Fonte dos critérios'][index]}<textarea disabled={disabled} value={current[key]} onChange={e=>onChange({...current,[key]:e.target.value})} /></label>)}
    {current.codes.map((code,index)=><div className="runtime-form-grid" key={index}><label>Código<input type="number" step="any" disabled={disabled} value={code.value} onChange={e=>onChange({...current,codes:current.codes.map((item,i)=>i===index?{...item,value:Number(e.target.value)}:item)})} /></label><label>Significado do código<input disabled={disabled} value={code.meaning} onChange={e=>onChange({...current,codes:current.codes.map((item,i)=>i===index?{...item,meaning:e.target.value}:item)})} /></label><button disabled={disabled} onClick={()=>onChange({...current,codes:current.codes.filter((_,i)=>i!==index)})}>Remover código</button></div>)}
    <button disabled={disabled} onClick={()=>onChange({...current,codes:[...current.codes,{value:current.codes.length+1,meaning:''}]})}>Adicionar código e significado</button>
    {scale&&<button disabled={disabled} onClick={()=>onChange(undefined)}>Remover escala desta revisão</button>}{!scale&&<p className="runtime-notice">Pendência: critérios/escala não registrados.</p>}
  </fieldset>;
}
