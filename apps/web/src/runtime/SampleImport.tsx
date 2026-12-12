import {useMemo,useRef,useState} from 'react';
import type {RuntimeDocument,RuntimeImportMappingProfile,RuntimeSampleImportInput,RuntimeSampleImportDecision,RuntimeSampleImportPreview,RuntimeWorkbook} from '@aimob/contracts';
import {mappingColumns,suggestMapping,type MappingDraft} from './import-mapping';
import {firstFilledRow,sha256Hex,sheetTable,tableCsv} from './workbook';
import {ColumnMappingEditor,SheetPicker} from './WorkbookMapping';

type Props={document:RuntimeDocument;editable:boolean;
  onPrepare:(input:RuntimeSampleImportInput,decisions:readonly RuntimeSampleImportDecision[],justification:string)=>Promise<RuntimeSampleImportPreview>;
  onConfirm:(input:RuntimeSampleImportInput,hash:string,decisions:readonly RuntimeSampleImportDecision[],justification:string)=>Promise<void>;
  /** Leitura de XLSX e `.xls` no núcleo; sem ela, só CSV é aceito. */
  onReadWorkbook?:(bytes:Uint8Array)=>Promise<RuntimeWorkbook>;
  onFindMapping?:(headers:readonly string[])=>Promise<RuntimeImportMappingProfile|null>;
  onForgetMapping?:(signature:string)=>Promise<void>};
type RowDecision={choice:''|'local'|'incoming';duplicate:''|'keep'|'discard';justification:string};
type LoadedWorkbook={fileName:string;sha256:string;workbook:RuntimeWorkbook};
const stateLabel=(state:boolean|null)=>state===null?'Estado desconhecido':state?'Excluído':'Ativo';
const message=(error:unknown,fallback:string)=>error instanceof Error?error.message:fallback;

export function SampleImport({document,editable,onPrepare,onConfirm,onReadWorkbook,onFindMapping,onForgetMapping}:Props) {
  const [csv,setCsv]=useState('');
  const [mode,setMode]=useState<RuntimeSampleImportInput['mode']>('merge');
  const [idColumn,setIdColumn]=useState('id');const [stateColumn,setStateColumn]=useState('');const [reasonColumn,setReasonColumn]=useState('');
  const [encoding,setEncoding]=useState<RuntimeSampleImportInput['mapping']['stateEncoding']>('canonical');
  const [loaded,setLoaded]=useState<LoadedWorkbook>();const [sheet,setSheet]=useState('');
  const [draft,setDraft]=useState<MappingDraft>();const [mappingConfirmed,setMappingConfirmed]=useState(false);
  const [preview,setPreview]=useState<RuntimeSampleImportPreview>();const [choices,setChoices]=useState<Record<string,RowDecision>>({});
  const [reason,setReason]=useState('');const [reviewed,setReviewed]=useState(false);const [busy,setBusy]=useState(false);const [error,setError]=useState('');
  const generation=useRef(0);const suggestion=useRef(0);
  const table=useMemo(()=>{
    const rows=loaded?.workbook.sheets.find(entry=>entry.name===sheet)?.rows;if(!rows)return undefined;
    try{return sheetTable(rows,firstFilledRow(rows));}catch(e){return message(e,'Aba inválida.');}
  },[loaded,sheet]);
  const columns=loaded&&typeof table==='object'&&draft?mappingColumns(table.headers,draft,document):null;
  const input:RuntimeSampleImportInput|undefined=loaded
    ?columns&&typeof table==='object'&&draft?{csv:tableCsv(table),mode,source:{fileName:loaded.fileName,fileSha256:loaded.sha256,sheet},
      mapping:{version:2,idColumn:'',stateColumn:null,justificationColumn:null,stateEncoding:draft.stateEncoding,columns}}:undefined
    :{csv,mode,mapping:{idColumn,stateColumn:stateColumn.trim()||null,justificationColumn:reasonColumn.trim()||null,stateEncoding:encoding}};
  const ready=Boolean(input)&&(!loaded||mappingConfirmed);
  const decisions:RuntimeSampleImportDecision[]=Object.entries(choices).flatMap(([id,decision])=>decision.choice||decision.duplicate
    ?[{id,...(decision.choice?{choice:decision.choice}:{}),...(decision.duplicate?{duplicate:decision.duplicate}:{}),justification:decision.justification}]:[]);
  const newIds=new Set(preview?.newIds);const changedIds=new Set(preview?.changedIds);
  function clearPreview(){setPreview(undefined);setChoices({});setReviewed(false);setError('');}
  function reset(){generation.current+=1;clearPreview();}
  function choose(id:string,patch:Partial<RowDecision>){setChoices(previous=>({...previous,[id]:{choice:'',duplicate:'',justification:'',...previous[id],...patch}}));setReviewed(false);}
  async function prepare() {
    if(!input)return;
    const attempt=++generation.current;setBusy(true);setError('');
    try{const next=await onPrepare(input,decisions,reason);if(attempt===generation.current){setPreview(next);setReviewed(true);}}
    catch(e){if(attempt===generation.current){setError(message(e,'Não foi possível preparar a importação.'));setReviewed(false);}}
    finally{if(attempt===generation.current)setBusy(false);}
  }
  async function suggest(workbook:LoadedWorkbook,name:string,useProfile=true) {
    const token=++suggestion.current;clearPreview();setSheet(name);setDraft(undefined);setMappingConfirmed(false);
    const rows=workbook.workbook.sheets.find(entry=>entry.name===name)?.rows??[];
    let headers:string[];try{headers=sheetTable(rows,firstFilledRow(rows)).headers;}catch{return;}
    const profile=useProfile&&onFindMapping?await onFindMapping(headers).catch(()=>null):null;
    if(token===suggestion.current)setDraft(suggestMapping(headers,document,profile));
  }
  async function readWorkbook(bytes:ArrayBuffer):Promise<RuntimeWorkbook> {
    if(!onReadWorkbook)throw new Error('A leitura de planilhas Excel exige o aplicativo desktop.');
    return onReadWorkbook(new Uint8Array(bytes));
  }
  async function fileImport(file:File) {
    const attempt=++generation.current;setBusy(true);setError('');setPreview(undefined);setChoices({});setReviewed(false);
    setLoaded(undefined);setSheet('');setDraft(undefined);setMappingConfirmed(false);
    try{
      const name=file.name.toLowerCase();
      if(name.endsWith('.csv')||name.endsWith('.txt')){const text=await file.text();if(attempt===generation.current)setCsv(text);return;}
      if(!name.endsWith('.xlsx')&&!name.endsWith('.xls'))throw new Error('Formato não suportado: use CSV, XLSX ou .xls.');
      const bytes=await file.arrayBuffer();
      const [workbook,sha256]=await Promise.all([readWorkbook(bytes),sha256Hex(bytes)]);
      if(attempt!==generation.current)return;
      const next={fileName:file.name,sha256,workbook};setLoaded(next);
      const only=workbook.sheets.length===1?workbook.sheets[0]:undefined;
      if(only)await suggest(next,only.name);
    }
    catch(e){if(attempt===generation.current)setError(message(e,'Arquivo inválido.'));}
    finally{if(attempt===generation.current)setBusy(false);}
  }
  async function forget() {
    if(!loaded||!draft?.signature||!onForgetMapping)return;
    setBusy(true);
    try{await onForgetMapping(draft.signature);await suggest(loaded,sheet,false);}
    catch(e){setError(message(e,'Não foi possível esquecer o mapeamento.'));}
    finally{setBusy(false);}
  }
  function discardWorkbook(){reset();suggestion.current+=1;setLoaded(undefined);setSheet('');setDraft(undefined);setMappingConfirmed(false);}
  async function confirm() {
    if(!input||!preview||!reviewed||!preview.canConfirm||!editable)return;
    setBusy(true);setError('');
    try{await onConfirm(input,preview.hash,decisions,reason);reset();}
    catch(e){setError(message(e,'Não foi possível confirmar a importação.'));setReviewed(false);}
    finally{setBusy(false);}
  }
  const accept=onReadWorkbook?'.csv,.xlsx,.xls':'.csv';
  return <details open={!document.sample.length||Boolean(preview)||Boolean(loaded)}><summary>Importar CSV ou Excel</summary>
    {!loaded&&<>
      <p>Cabeçalho esperado: id;{[document.dependent,...document.variables].map(variable=>variable.key).join(';')}. CSV com ponto e vírgula aceita vírgula decimal. Metadados opcionais: source;collectedAt (AAAA-MM-DD);dataNature (offer, transaction, assessment, other). {onReadWorkbook?'Planilhas Excel (XLSX e .xls) passam pela escolha da aba e pelo mapeamento das colunas.':'Planilhas Excel exigem o aplicativo desktop.'}</p>
      <p>Sem coluna de estado, IDs existentes conservam a decisão local e elementos novos entram ativos. Configure a coluna para reproduzir estados exportados.</p>
      <label>Conteúdo CSV<textarea className="runtime-csv" disabled={!editable||busy} value={csv} onChange={event=>{reset();setCsv(event.target.value);}} /></label>
      <div className="runtime-form-grid">
        <label>Coluna de ID<input disabled={!editable||busy} value={idColumn} onChange={event=>{reset();setIdColumn(event.target.value);}} /></label>
        <label>Coluna de estado<input disabled={!editable||busy} placeholder="Ex.: excluded ou estado" value={stateColumn} onChange={event=>{reset();setStateColumn(event.target.value);}} /></label>
        <label>Codificação do estado<select disabled={!editable||busy} value={encoding} onChange={event=>{reset();setEncoding(event.target.value as typeof encoding);}}><option value="canonical">Canônica: active/false, excluded/true</option><option value="asterisk">Marcação exportada: * excluído, vazio ativo</option></select></label>
        <label>Coluna da justificativa original<input disabled={!editable||busy} placeholder="Ex.: justification" value={reasonColumn} onChange={event=>{reset();setReasonColumn(event.target.value);}} /></label>
      </div>
    </>}
    {loaded&&<section aria-label="Planilha selecionada"><p>Arquivo: {loaded.fileName}. <button disabled={busy} onClick={discardWorkbook}>Descartar planilha</button></p>
      {loaded.workbook.sheets.length>1&&<SheetPicker workbook={loaded.workbook} sheet={sheet} disabled={!editable||busy} onChoose={name=>void suggest(loaded,name)} />}
      {!sheet&&<p role="status">Escolha a aba para continuar; sem escolha não há prévia.</p>}
      {typeof table==='string'&&<p role="alert" className="runtime-error">{table}</p>}
      {typeof table==='object'&&draft&&<ColumnMappingEditor document={document} table={table} draft={draft} disabled={!editable||busy} confirmed={mappingConfirmed}
        onChange={next=>{reset();setDraft(next);}} onConfirm={value=>{reset();setMappingConfirmed(value);}} onForget={()=>void forget()} />}
    </section>}
    <div className="runtime-form-grid"><label>Operação<select disabled={!editable||busy} value={mode} onChange={event=>{reset();setMode(event.target.value as typeof mode);}}><option value="merge">Mesclar por ID e manter os demais</option><option value="replace">Substituir amostra nesta revisão</option></select></label></div>
    <div className="runtime-actions"><button disabled={!editable||busy||!ready||(!loaded&&!csv.trim())} onClick={()=>void prepare()}>Preparar importação</button>
      <label>Selecionar arquivo<input aria-label="Importar arquivo" type="file" accept={accept} disabled={!editable||busy} onChange={event=>{const file=event.target.files?.[0];if(file)void fileImport(file);event.target.value='';}} /></label></div>
    {error&&<p role="alert" className="runtime-error">{error}</p>}
    {preview&&<section aria-label="Prévia da importação"><h3>Prévia da importação</h3>
      <p>Antes: {preview.before.active} ativos · {preview.before.excluded} excluídos · {preview.before.preserved} preservados.</p>
      <p>Depois das decisões apresentadas: {preview.after.active} ativos · {preview.after.excluded} excluídos · {preview.after.preserved} preservados · {preview.after.unresolved} estados desconhecidos.</p>
      {!reviewed&&<p className="runtime-notice">Atualize a prévia para conferir as contagens das decisões escolhidas.</p>}
      <p>Novos: {preview.newIds.length} · Alterados: {preview.changedIds.length} · Removidos nesta revisão: {preview.removedIds.join(', ')||'nenhum'}.</p>
      <div className="runtime-table-wrap"><table><thead><tr><th scope="col">Linha / ID</th><th scope="col">Dados importados</th><th scope="col">Decisão local</th><th scope="col">Estado importado</th><th scope="col">Decisão da importação</th></tr></thead><tbody>{preview.rows.map(row=>{
        const id=row.incoming.id;const stateDecision=(row.conflict||row.missingOriginalReason)&&!row.issue;const duplicateOf=row.duplicateOf??null;
        return <tr key={id}>
        <th scope="row" className="runtime-row-header">{row.line} / {id} · {newIds.has(id)?'Novo':changedIds.has(id)?'Alterado':'Existente'}</th>
        <td>{Object.entries(row.incoming.values).map(([key,value])=><div key={key}>{key}: {value.toLocaleString('pt-BR')}</div>)}{Object.entries(row.incoming.textValues??{}).map(([key,value])=><div key={key}>{key}: {value}</div>)}{row.incoming.source}</td>
        <td>{row.current?<>{stateLabel(row.current.excluded)}<p>{row.current.justification||'Sem justificativa local'}</p></>:'Novo elemento'}</td>
        <td>{stateLabel(row.incomingState)}<p>{row.incoming.justification}</p>{row.missingOriginalReason&&<p>Justificativa original indisponível. Registre somente a razão de transcrição/reprodução; não atribua motivo ao avaliador anterior.</p>}{row.issue&&<p role="alert" className="runtime-error">{row.issue}</p>}
          {duplicateOf&&<p role="alert">Mesmos valores do elemento {duplicateOf} nas variáveis mapeadas.</p>}</td>
        <td>{stateDecision||duplicateOf?<>
          {duplicateOf&&<label>Duplicata {id}<select disabled={!editable||busy} value={choices[id]?.duplicate??''} onChange={event=>choose(id,{duplicate:event.target.value as RowDecision['duplicate']})}><option value="">Decisão pendente</option><option value="keep">Manter o elemento</option><option value="discard">Descartar o elemento</option></select></label>}
          {stateDecision&&<label>Decisão para {id}<select disabled={!editable||busy} value={choices[id]?.choice??''} onChange={event=>choose(id,{choice:event.target.value as RowDecision['choice']})}><option value="">Decisão pendente</option>{row.current&&<option value="local">Preservar estado e justificativa locais</option>}<option value="incoming">Usar estado e justificativa da importação</option></select></label>}
          <label>Justificativa da decisão para {id}<textarea disabled={!editable||busy} value={choices[id]?.justification??''} onChange={event=>choose(id,{justification:event.target.value})} /></label>
        </>:'Sem conflito de decisão'}</td>
      </tr>;})}</tbody></table></div>
      <label>Justificativa da importação<textarea disabled={!editable||busy} value={reason} onChange={event=>{setReason(event.target.value);setReviewed(false);}} /></label>
      {preview.blockingIssues.length>0&&<div role="status"><p>Pendências apuradas na prévia:</p><ul>{preview.blockingIssues.map((issue,index)=><li key={index}>{issue}</li>)}</ul></div>}
      <small>Proposta: {preview.hash}. A confirmação grava uma nova revisão com autoria e auditoria{loaded?', a aba, o mapeamento, as unidades e o hash do arquivo de origem':''}.</small>
      <div className="runtime-actions"><button disabled={!editable||busy||!input} onClick={()=>void prepare()}>Atualizar prévia das decisões</button><button className="primary" disabled={!editable||busy||!preview.canConfirm||!reviewed} onClick={()=>void confirm()}>Confirmar importação</button><button disabled={busy} onClick={reset}>Cancelar importação</button></div>
    </section>}
  </details>;
}
