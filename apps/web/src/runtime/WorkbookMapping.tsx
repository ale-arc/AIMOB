import type {RuntimeDocument,RuntimeWorkbook} from '@aimob/contracts';
import {defaultUnit,isNumericTarget,targetOptions,type MappingDraft} from './import-mapping';
import {filledRows,type SheetTable} from './workbook';

const PREVIEW_ROWS=3;

/** Escolha da aba: nome, quantidade de linhas e as primeiras linhas de cada uma. */
export function SheetPicker({workbook,sheet,disabled,onChoose}:{workbook:RuntimeWorkbook;sheet:string;disabled:boolean;onChoose:(name:string)=>void}) {
  return <fieldset><legend>Aba da planilha</legend>
    {workbook.sheets.map(entry=><div key={entry.name}>
      <label><input type="radio" name="sample-import-sheet" disabled={disabled} checked={entry.name===sheet} onChange={()=>onChoose(entry.name)} />{entry.name} · {filledRows(entry.rows)} linhas</label>
      <small>{entry.rows.filter(row=>row.some(Boolean)).slice(0,PREVIEW_ROWS).map(row=>row.filter(Boolean).join(' · ')).join(' | ')||'Aba vazia'}</small>
    </div>)}
  </fieldset>;
}

type EditorProps={document:RuntimeDocument;table:SheetTable;draft:MappingDraft;disabled:boolean;confirmed:boolean;
  onChange:(draft:MappingDraft)=>void;onConfirm:(confirmed:boolean)=>void;onForget:()=>void};

const notices={
  profile:'Mapeamento memorizado sugerido para estes cabeçalhos. Confira cada destino antes de confirmar.',
  auto:'Destinos sugeridos pela chave ou pelo rótulo das variáveis. Confira cada destino antes de confirmar.',
};

/** Destino e unidade de cada coluna; nenhuma sugestão vale sem a confirmação explícita. */
export function ColumnMappingEditor({document,table,draft,disabled,confirmed,onChange,onConfirm,onForget}:EditorProps) {
  const options=targetOptions(document);
  const update=(header:string,patch:Partial<MappingDraft['columns'][string]>)=>{
    const current=draft.columns[header]??{target:'',unit:'',hint:''};
    const next={...current,...patch};
    if(patch.target!==undefined)next.unit=defaultUnit(document,patch.target);
    onChange({...draft,columns:{...draft.columns,[header]:next}});onConfirm(false);
  };
  const pending=table.headers.filter(header=>!draft.columns[header]?.target);
  return <section aria-label="Mapeamento das colunas"><h3>Mapeamento das colunas</h3>
    <p className="runtime-notice">{notices[draft.source]}</p>
    {draft.source==='profile'&&<button disabled={disabled} onClick={onForget}>Esquecer mapeamento memorizado</button>}
    <div className="runtime-table-wrap"><table><thead><tr><th scope="col">Coluna</th><th scope="col">Primeiros valores</th><th scope="col">Destino</th><th scope="col">Unidade declarada</th></tr></thead><tbody>
      {table.headers.map((header,index)=>{const entry=draft.columns[header];const unit=defaultUnit(document,entry?.target??'');return <tr key={header}>
        <th scope="row" className="runtime-row-header">{header}{entry?.hint&&<p><small>{entry.hint}</small></p>}</th>
        <td>{table.rows.slice(0,PREVIEW_ROWS).map(row=>row[index]).filter(Boolean).join(' · ')}</td>
        <td><label>Destino da coluna {header}<select disabled={disabled} value={entry?.target??''} onChange={event=>update(header,{target:event.target.value})}>
          <option value="">Destino pendente</option>{options.map(option=><option key={option.value} value={option.value}>{option.label}</option>)}
        </select></label></td>
        <td>{entry&&isNumericTarget(document,entry.target)?<label>Unidade da coluna {header}<input disabled={disabled} value={entry.unit} placeholder={unit} onChange={event=>{onChange({...draft,columns:{...draft.columns,[header]:{...entry,unit:event.target.value}}});onConfirm(false);}} /></label>:entry?.target?'Sem unidade: o destino não é numérico.':'Sem unidade: destino pendente.'}
          {entry&&isNumericTarget(document,entry.target)&&<small>Variável em {unit||'sem unidade'}; não há conversão automática.</small>}</td>
      </tr>;})}
    </tbody></table></div>
    {Object.values(draft.columns).some(entry=>entry.target==='state')&&<label>Codificação do estado<select disabled={disabled} value={draft.stateEncoding} onChange={event=>{onChange({...draft,stateEncoding:event.target.value as MappingDraft['stateEncoding']});onConfirm(false);}}><option value="canonical">Canônica: active/false, excluded/true</option><option value="asterisk">Marcação exportada: * excluído, vazio ativo</option></select></label>}
    {pending.length>0&&<p role="status">Destinos pendentes: {pending.join(', ')}. Escolha um destino ou "Ignorar coluna".</p>}
    <label><input type="checkbox" disabled={disabled||pending.length>0} checked={confirmed} onChange={event=>onConfirm(event.target.checked)} />Confirmo o mapeamento desta aba</label>
  </section>;
}
