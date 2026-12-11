import {describe,it,expect} from 'bun:test';
import {createRequire} from 'node:module';
import {Workbook} from 'exceljs';
import type {RuntimeDocument} from '@aimob/contracts';
import {newDocument} from './document';
import {mappingColumns,suggestMapping} from './import-mapping';
import {readNumber} from './decimal';
import {readXlsxWorkbook,sheetTable,tableCsv} from './workbook';

const withText=():RuntimeDocument=>({...newDocument(),variables:[...newDocument().variables,{key:'bairro',label:'Bairro',unit:'',representation:'text'}]});

/** O JSZip que o próprio `exceljs` usa, para mexer nas partes do arquivo. */
const unzip=async(workbook:Workbook)=>createRequire(createRequire(import.meta.url).resolve('exceljs'))('jszip').loadAsync(await workbook.xlsx.writeBuffer());
const firstRow=async(bytes:ArrayBuffer)=>(await readXlsxWorkbook(bytes)).sheets[0]?.rows[0];

const LINK='https://example.com';

/**
 * Primeira linha lida depois de ligar suas células ao link. O `exceljs` só grava link como texto,
 * então um link auxiliar na linha 2 cria o relacionamento, reapontado para as células pedidas.
 */
async function linkedRow(workbook:Workbook,refs:readonly string[]){
  workbook.worksheets[0]!.getCell('A2').value={text:'x',hyperlink:LINK};
  const zip=await unzip(workbook);const path='xl/worksheets/sheet1.xml';
  const xml:string=await zip.file(path).async('string');
  zip.file(path,xml.replace(/<hyperlink ref="A2"([^>]*?)\/>/,(_,attributes:string)=>refs.map(ref=>`<hyperlink ref="${ref}"${attributes}/>`).join('')));
  return firstRow(await zip.generateAsync({type:'arraybuffer'}));
}

describe('Leitura de abas e recorte da tabela',()=>{
  it('lê todas as abas do XLSX com a mesma semântica do leitor .xls',async()=>{
    const workbook=new Workbook();
    workbook.addWorksheet('Modelo').addRow(['Resumo']);
    const data=workbook.addWorksheet('Dados');data.addRow([]);data.addRow([null,'id','área']);data.addRow([null,'E-1',72.5]);
    data.addRow([null,'E-2',{formula:'1/0',result:{error:'#DIV/0!'}}]);
    const read=await readXlsxWorkbook(await workbook.xlsx.writeBuffer() as ArrayBuffer);
    expect(read.sheets.map(sheet=>sheet.name)).toEqual(['Modelo','Dados']);
    expect(read.sheets[1]?.rows[2]).toEqual(['','E-1','72,5']);
    expect(read.sheets[1]?.rows[3]).toEqual(['','E-2','#DIV/0!']);
  });
  it('escreve números da planilha em pt-BR, com milhar e sem expoente, que o leitor estrito aceita',async()=>{
    const workbook=new Workbook();
    const data=workbook.addWorksheet('Dados');data.addRow(['id','área','preço']);
    data.addRow(['E-1',6500.25,1234567.5]);data.addRow(['E-2',650.125,1e21]);data.addRow(['E-3',1e-7,0]);
    const rows=(await readXlsxWorkbook(await workbook.xlsx.writeBuffer() as ArrayBuffer)).sheets[0]?.rows??[];
    expect(rows.slice(1)).toEqual([['E-1','6500,25','1234567,5'],['E-2','650,125','1000000000000000000000'],['E-3','0,0000001','0']]);
    expect(rows.slice(1).map(row=>row.slice(1).map(readNumber))).toEqual([[6500.25,1234567.5],[650.125,1e21],[1e-7,0]]);
  });
  it('conserva texto e URL do link, texto composto, data nativa e número como texto',async()=>{
    const workbook=new Workbook();const data=workbook.addWorksheet('Dados');
    data.addRow([{text:'Anúncio original',hyperlink:'https://example.com/imovel/1'},{richText:[{text:'Fonte '},{text:'profissional'}]},new Date('2026-10-01T00:00:00Z'),1001]);
    const rows=(await readXlsxWorkbook(await workbook.xlsx.writeBuffer() as ArrayBuffer)).sheets[0]?.rows;
    expect(rows).toEqual([['Anúncio original (https://example.com/imovel/1)','Fonte profissional','2026-10-01','1001']]);
  });
  it('não toma por data a unidade escapada no formato, nem altera o número',async()=>{
    const formats=['0\\ \\m','#,##0.00\\ \\m\\²','0_m','0*m','0" mm"','[Red]0'];
    const workbook=new Workbook();const data=workbook.addWorksheet('Dados');
    data.addRow(formats.map(()=>0.123456789012));
    data.addRow(formats.map(()=>({formula:'A1',result:72.5})));
    for(const row of [1,2])formats.forEach((numFmt,index)=>{data.getRow(row).getCell(index+1).numFmt=numFmt;});
    const rows=(await readXlsxWorkbook(await workbook.xlsx.writeBuffer() as ArrayBuffer)).sheets[0]?.rows;
    expect(rows).toEqual([formats.map(()=>'0,123456789012'),formats.map(()=>'72,5')]);
  });
  it('continua lendo como data os formatos de data e hora',async()=>{
    const formats=['dd/mm/yyyy','yyyy-mm-dd','dd/mm/yyyy hh:mm','[$-416]d" de "mmmm\\ yyyy','DD/MM/YYYY','YYYY'];
    const workbook=new Workbook();const data=workbook.addWorksheet('Dados');
    data.addRow(formats.map(()=>new Date('2026-10-01T13:30:00Z')));
    formats.forEach((numFmt,index)=>{data.getRow(1).getCell(index+1).numFmt=numFmt;});
    const rows=(await readXlsxWorkbook(await workbook.xlsx.writeBuffer() as ArrayBuffer)).sheets[0]?.rows;
    expect(rows).toEqual([formats.map(()=>'2026-10-01')]);
  });
  it('conserva o resultado que não é número de uma fórmula em célula de data',async()=>{
    const results=['a','45000','',true,{error:'#N/A'}] as const;
    const workbook=new Workbook();const data=workbook.addWorksheet('Dados');
    data.addRow(results.map(result=>({formula:'Z1',result})));
    results.forEach((_,index)=>{data.getRow(1).getCell(index+1).numFmt='dd/mm/yyyy';});
    expect(await firstRow(await workbook.xlsx.writeBuffer() as ArrayBuffer)).toEqual(['a','45000','','true','#N/A']);
  });
  it('conserva o número fora da faixa de datas do Excel numa célula de data',async()=>{
    const numbers=[1e12,-1,2958466,2958465,0];
    const workbook=new Workbook();const data=workbook.addWorksheet('Dados');
    data.addRow([...numbers,{formula:'Z1',result:1e12}]);
    numbers.forEach((_,index)=>{data.getRow(1).getCell(index+1).numFmt='dd/mm/yyyy';});
    data.getCell('F1').numFmt='dd/mm/yyyy';
    expect(await firstRow(await workbook.xlsx.writeBuffer() as ArrayBuffer)).toEqual(['1000000000000','-1','2958466','9999-12-31','1899-12-30','1000000000000']);
  });
  it('aplica a faixa de datas no sistema de 1904',async()=>{
    const workbook=new Workbook();workbook.properties.date1904=true;
    const data=workbook.addWorksheet('Dados');data.addRow([44834,2957003,2957004]);
    for(const cell of ['A1','B1','C1'])data.getCell(cell).numFmt='dd/mm/yyyy';
    expect(await firstRow(await workbook.xlsx.writeBuffer() as ArrayBuffer)).toEqual(['2026-10-01','9999-12-31','2957004']);
  });
  it('mantém como data o resultado numérico de uma fórmula em célula de data',async()=>{
    const workbook=new Workbook();const data=workbook.addWorksheet('Dados');
    data.addRow([{formula:'Z1',result:46296}]);data.getCell('A1').numFmt='dd/mm/yyyy';
    expect(await firstRow(await workbook.xlsx.writeBuffer() as ArrayBuffer)).toEqual(['2026-10-01']);
  });
  it('lê resultado vazio, zero ou falso de fórmula, também em célula mesclada',async()=>{
    const workbook=new Workbook();const data=workbook.addWorksheet('Dados');
    data.addRow([{formula:'""',result:''},{formula:'0',result:0},{formula:'1>2',result:false}]);
    data.mergeCells('B1:B2');
    const rows=(await readXlsxWorkbook(await workbook.xlsx.writeBuffer() as ArrayBuffer)).sheets[0]?.rows;
    expect(rows).toEqual([['','0','false'],['','0','']]);
  });
  it('formata o conteúdo do link como o das demais células, sem a URL em número e data',async()=>{
    const workbook=new Workbook();const data=workbook.addWorksheet('Dados');
    data.addRow([72.5,new Date('2026-10-01T00:00:00Z'),{formula:'A1',result:1234.5},{formula:'B1',result:46296},{formula:'0',result:0}]);
    data.getCell('B1').numFmt='dd/mm/yyyy';data.getCell('D1').numFmt='dd/mm/yyyy';
    expect(await linkedRow(workbook,['A1','B1','C1','D1','E1'])).toEqual(['72,5','2026-10-01','1234,5','2026-10-01','0']);
  });
  it('mantém a URL junto do texto, do erro e do texto composto com link, mas não da célula vazia',async()=>{
    const workbook=new Workbook();const data=workbook.addWorksheet('Dados');
    data.addRow([{formula:'Z1',result:'Anúncio'},{formula:'1/0',result:{error:'#DIV/0!'}},{richText:[{text:'Fonte '},{text:'profissional'}]},{formula:'""',result:''},LINK]);
    data.getCell('A1').numFmt='dd/mm/yyyy';
    expect(await linkedRow(workbook,['A1','B1','C1','D1','E1'])).toEqual([`Anúncio (${LINK})`,`#DIV/0! (${LINK})`,`Fonte profissional (${LINK})`,'',LINK]);
  });
  it('abre XLSX sem a parte de estilos, que é opcional',async()=>{
    const workbook=new Workbook();workbook.addWorksheet('Dados').addRow(['E-1',72.5]);
    const zip=await unzip(workbook);zip.remove('xl/styles.xml');
    const bytes:ArrayBuffer=await zip.generateAsync({type:'arraybuffer'});
    expect((await readXlsxWorkbook(bytes)).sheets[0]?.rows).toEqual([['E-1','72,5']]);
  });
  it('recorta a partir do cabeçalho, sem a coluna vazia nem linhas em branco',()=>{
    const rows=[[],['','Endereço','Bairro','Área','Valor Unitário',''],[],[],
      ['','Rua A, 10','Centro','360','900',''],['','Rua B, 2','Savassi','400','1.050,5','*']];
    const table=sheetTable(rows,1);
    expect(table.headers).toEqual(['Endereço','Bairro','Área','Valor Unitário','Coluna F']);
    expect(table.rows).toHaveLength(2);
    expect(tableCsv(table).split('\n')[2]).toBe('"Rua B, 2";"Savassi";"400";"1.050,5";"*"');
  });
});

describe('Sugestão de mapeamento',()=>{
  const headers=['Endereço','Bairro','Área','Valor Unitário','Coluna F'];
  it('sem perfil, sugere pela chave ou pelo rótulo e deixa pendente o que não casa',()=>{
    const draft=suggestMapping(headers,withText(),null);
    expect(draft.source).toBe('auto');expect(draft.stateEncoding).toBe('canonical');
    expect(draft.columns['Bairro']?.target).toBe('variable:bairro');
    expect(draft.columns['Área']?.target).toBe('variable:area');
    expect(draft.columns['Coluna F']?.target).toBe('');
    expect(draft.columns['Endereço']).toMatchObject({target:'',hint:''});
    expect(mappingColumns(headers,draft,withText())).toBeNull();
  });
  it('propõe o mapeamento memorizado e deixa pendente o destino que não existe no caso',()=>{
    const profile={signature:'a'.repeat(64),headers,stateEncoding:'canonical' as const,updatedAt:'2026-12-10',columns:[
      {column:'endereço',target:{kind:'metadata' as const,field:'address' as const}},{column:'Bairro',target:{kind:'variable' as const,key:'bairro'}},
      {column:'Área',target:{kind:'variable' as const,key:'area'},unit:'m²'},{column:'Valor Unitário',target:{kind:'variable' as const,key:'unit_price'}},
      {column:'Coluna F',target:{kind:'ignore' as const}},
    ]};
    const draft=suggestMapping(headers,newDocument(),profile);
    expect(draft.source).toBe('profile');
    expect(draft.columns['Bairro']).toMatchObject({target:'',hint:expect.stringContaining('indisponível')});
    expect(draft.columns['Endereço']?.target).toBe('metadata:address');
    const complete=suggestMapping(headers,withText(),profile);
    expect(mappingColumns(headers,complete,withText())).toContainEqual({column:'Valor Unitário',target:{kind:'variable',key:'unit_price'},unit:'R$/m²'});
  });
});
