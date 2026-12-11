import {render,screen,fireEvent,waitFor} from '@testing-library/react';
import {it,expect} from '#test';
import type {RuntimeImportMappingProfile,RuntimeSampleImportDecision,RuntimeSampleImportInput,RuntimeSampleImportPreview,RuntimeWorkbook} from '@aimob/contracts';
import {SampleImport} from './SampleImport';
import {newDocument} from './document';

const preview:RuntimeSampleImportPreview={hash:'h',canConfirm:false,blockingIssues:[],before:{preserved:0,active:0,excluded:0,unresolved:0},after:{preserved:2,active:2,excluded:0,unresolved:0},
  rows:[
    {line:2,incoming:{id:'E-1',values:{area:60,unit_price:900},excluded:false,justification:'',source:''},current:null,incomingState:false,conflict:false,missingOriginalReason:false,issue:null,duplicateOf:null},
    {line:3,incoming:{id:'E-2',values:{area:60,unit_price:900},excluded:false,justification:'',source:''},current:null,incomingState:false,conflict:false,missingOriginalReason:false,issue:null,duplicateOf:'E-1'},
  ],newIds:['E-1','E-2'],changedIds:[],removedIds:[],missingOriginalReasonIds:[]};

/** Pasta já lida pelo núcleo, como o cliente entrega: o componente não lê o arquivo. */
const reader=(sheets:RuntimeWorkbook['sheets'])=>async()=>({sheets});
const file=(name:string)=>new File([new Uint8Array([0x50,0x4b,0x03,0x04])],name);
const twoSheets=reader([{name:'Resumo',rows:[['Estudo']]},
  {name:'Amostra',rows:[['Código','Área (m²)','Preço unitário'],['E-1','60','900'],['E-2','60','900']]}]);

it('exige a escolha da aba e a confirmação do mapeamento antes da prévia e pede decisão sobre duplicata',async()=>{
  let prepared:RuntimeSampleImportInput|undefined;let confirmed:readonly RuntimeSampleImportDecision[]|undefined;
  render(<SampleImport document={newDocument()} editable onFindMapping={async()=>null} onReadWorkbook={twoSheets}
    onPrepare={async(input,decisions)=>{prepared=input;return decisions.length?{...preview,canConfirm:true}:preview;}}
    onConfirm={async(_input,_hash,decisions)=>{confirmed=decisions;}} />);
  fireEvent.change(screen.getByLabelText('Importar arquivo'),{target:{files:[file('pesquisa.xlsx')]}});
  await screen.findByText(/Escolha a aba para continuar/);
  expect(screen.getByRole('button',{name:'Preparar importação'})).toBeDisabled();
  expect(screen.getByText(/Amostra · 3 linhas/)).toBeInTheDocument();

  fireEvent.click(screen.getByLabelText(/Amostra · 3 linhas/));
  await screen.findByLabelText('Destino da coluna Código');
  expect(screen.getByLabelText('Destino da coluna Área (m²)')).toHaveValue('variable:area');
  expect(screen.getByLabelText('Destino da coluna Código')).toHaveValue('');
  expect(screen.getByLabelText('Confirmo o mapeamento desta aba')).toBeDisabled();
  fireEvent.change(screen.getByLabelText('Destino da coluna Código'),{target:{value:'id'}});
  fireEvent.change(screen.getByLabelText('Destino da coluna Preço unitário'),{target:{value:'variable:unit_price'}});
  expect(screen.getByLabelText('Unidade da coluna Área (m²)')).toHaveValue('m²');
  expect(screen.getByRole('button',{name:'Preparar importação'})).toBeDisabled();
  fireEvent.click(screen.getByLabelText('Confirmo o mapeamento desta aba'));
  fireEvent.click(screen.getByRole('button',{name:'Preparar importação'}));

  await screen.findByLabelText('Duplicata E-2');
  expect(prepared).toMatchObject({mapping:{version:2,columns:[
    {column:'Código',target:{kind:'id'}},{column:'Área (m²)',target:{kind:'variable',key:'area'},unit:'m²'},
    {column:'Preço unitário',target:{kind:'variable',key:'unit_price'},unit:'R$/m²'},
  ]},source:{fileName:'pesquisa.xlsx',sheet:'Amostra'}});
  expect(prepared?.source?.fileSha256).toMatch(/^[0-9a-f]{64}$/);
  expect(prepared?.csv.split('\n')[1]).toBe('"E-1";"60";"900"');

  fireEvent.change(screen.getByLabelText('Duplicata E-2'),{target:{value:'discard'}});
  fireEvent.change(screen.getByLabelText('Justificativa da decisão para E-2'),{target:{value:'Mesmo imóvel anunciado duas vezes.'}});
  fireEvent.click(screen.getByRole('button',{name:'Atualizar prévia das decisões'}));
  await waitFor(()=>expect(screen.getByRole('button',{name:'Confirmar importação'})).not.toBeDisabled());
  fireEvent.click(screen.getByRole('button',{name:'Confirmar importação'}));
  await waitFor(()=>expect(confirmed).toEqual([{id:'E-2',duplicate:'discard',justification:'Mesmo imóvel anunciado duas vezes.'}]));
});

it('propõe o mapeamento memorizado como sugestão e permite esquecê-lo',async()=>{
  const profile:RuntimeImportMappingProfile={signature:'b'.repeat(64),headers:[],stateEncoding:'canonical',updatedAt:'2026-12-10',columns:[
    {column:'Código',target:{kind:'id'}},{column:'Área (m²)',target:{kind:'variable',key:'area'},unit:'m²'},{column:'Preço unitário',target:{kind:'variable',key:'unit_price'}},
  ]};
  const forgotten:string[]=[];
  const oneSheet=reader([{name:'Amostra',rows:[['Código','Área (m²)','Preço unitário'],['E-1','60','900']]}]);
  render(<SampleImport document={newDocument()} editable onFindMapping={async()=>forgotten.length?null:profile} onForgetMapping={async signature=>{forgotten.push(signature);}} onReadWorkbook={oneSheet}
    onPrepare={async()=>preview} onConfirm={async()=>{}} />);
  fireEvent.change(screen.getByLabelText('Importar arquivo'),{target:{files:[file('uma-aba.xlsx')]}});
  await screen.findByText(/Mapeamento memorizado sugerido/);
  expect(screen.queryByText(/Escolha a aba/)).toBeNull();
  expect(screen.getByLabelText('Destino da coluna Código')).toHaveValue('id');
  expect(screen.getByRole('button',{name:'Preparar importação'})).toBeDisabled();
  fireEvent.click(screen.getByRole('button',{name:'Esquecer mapeamento memorizado'}));
  await waitFor(()=>expect(forgotten).toEqual(['b'.repeat(64)]));
  await screen.findByText(/Destinos sugeridos pela chave/);
  expect(screen.getByLabelText('Destino da coluna Código')).toHaveValue('');
});

it('sem o leitor do núcleo, aceita só CSV e explica por que recusa a planilha',async()=>{
  render(<SampleImport document={newDocument()} editable onPrepare={async()=>preview} onConfirm={async()=>{}} />);
  expect(screen.getByLabelText('Importar arquivo')).toHaveAttribute('accept','.csv');
  fireEvent.change(screen.getByLabelText('Importar arquivo'),{target:{files:[file('pesquisa.xlsx')]}});
  await screen.findByText('A leitura de planilhas Excel exige o aplicativo desktop.');
});
