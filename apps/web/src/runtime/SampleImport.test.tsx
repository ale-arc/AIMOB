import {render,screen,fireEvent,waitFor} from '@testing-library/react';
import {it,expect} from '#test';
import {SampleImport} from './SampleImport';
import {newDocument} from './document';
import type {RuntimeSampleImportDecision,RuntimeSampleImportPreview} from '@aimob/contracts';

const preview:RuntimeSampleImportPreview={hash:'prepared-hash',canConfirm:false,blockingIssues:[],before:{preserved:0,active:0,excluded:0,unresolved:0},after:{preserved:1,active:0,excluded:1,unresolved:0},
  rows:[{line:2,incoming:{id:'E-7',values:{area:100,unit_price:1000},excluded:true,justification:'',source:''},current:null,incomingState:true,conflict:false,missingOriginalReason:true,issue:null}],
  newIds:['E-7'],changedIds:[],removedIds:[],missingOriginalReasonIds:['E-7']};

it('prepara e cancela sem alterar a amostra e exige decisão de transcrição antes de confirmar',async()=>{
  const document=newDocument();let confirmed:readonly RuntimeSampleImportDecision[]|undefined;
  render(<SampleImport document={document} editable onPrepare={async(_input,decisions)=>decisions.length?{...preview,canConfirm:true}:preview} onConfirm={async(_input,_hash,decisions)=>{confirmed=decisions;}} />);
  fireEvent.change(screen.getByLabelText('Conteúdo CSV'),{target:{value:'id;area;unit_price;estado\nE-7;100;1000;*'}});
  fireEvent.click(screen.getByRole('button',{name:'Preparar importação'}));
  await screen.findByText(/Justificativa original indisponível/);
  expect(screen.getByRole('rowheader',{name:'2 / E-7 · Novo'})).toBeInTheDocument();
  expect(screen.getByRole('button',{name:'Confirmar importação'})).toBeDisabled();
  expect(document.sample).toHaveLength(0);
  fireEvent.click(screen.getByRole('button',{name:'Cancelar importação'}));
  expect(confirmed).toBeUndefined();expect(document.sample).toHaveLength(0);
  fireEvent.click(screen.getByRole('button',{name:'Preparar importação'}));
  await screen.findByLabelText('Decisão para E-7');
  fireEvent.change(screen.getByLabelText('Decisão para E-7'),{target:{value:'incoming'}});
  fireEvent.change(screen.getByLabelText('Justificativa da decisão para E-7'),{target:{value:'Transcrever a exclusão observada, sem atribuir motivo ao autor original.'}});
  fireEvent.change(screen.getByLabelText('Justificativa da importação'),{target:{value:'Reproduzir a amostra observada na fonte de referência.'}});
  fireEvent.click(screen.getByRole('button',{name:'Atualizar prévia das decisões'}));
  await waitFor(()=>expect(screen.getByRole('button',{name:'Confirmar importação'})).not.toBeDisabled());
  fireEvent.click(screen.getByRole('button',{name:'Confirmar importação'}));
  await waitFor(()=>expect(confirmed).toEqual([{id:'E-7',choice:'incoming',justification:'Transcrever a exclusão observada, sem atribuir motivo ao autor original.'}]));
});
