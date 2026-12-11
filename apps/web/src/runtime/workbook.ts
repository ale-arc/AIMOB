import type {RuntimeWorkbook} from '@aimob/contracts';
import type {Cell} from 'exceljs';
import {numberToPtBr} from './decimal';
import {keepNumbers} from './xlsx-number-format';

/** Tabela extraída de uma aba: cabeçalhos únicos e linhas de dados não vazias. */
export type SheetTable={headers:string[];rows:string[][]};

/** Texto para comparar cabeçalhos: sem acentos, espaços colapsados e em minúsculas. */
export const normalized=(text:string)=>text.normalize('NFD').replace(/[̀-ͯ]/g,'').replace(/\s+/g,' ').trim().toLowerCase();

/**
 * Valor da célula; na fórmula, o resultado gravado no arquivo. `cell.value` o omite quando é
 * vazio, zero ou falso, e a biblioteca não guarda o resultado de texto vazio.
 */
function cellValue({master}:Cell):unknown {
  const {value}=master;
  return value&&typeof value==='object'&&('formula' in value||'sharedFormula' in value)?master.result??'':value;
}

/**
 * Texto de um valor de célula XLSX com a mesma semântica do leitor `.xls` do núcleo: número no
 * decimal pt-BR com vírgula e sem expoente, vazio como texto vazio e erro como o literal do Excel.
 */
function valueText(value:unknown,where:string):string {
  if(value instanceof Date)return value.toISOString().slice(0,10);
  if(value&&typeof value==='object'){
    if('error' in value)return String(value.error);
    if('hyperlink' in value&&'text' in value)return linkText(value.text,String(value.hyperlink),where);
    if('richText' in value&&Array.isArray(value.richText))return value.richText.map((part:{text:string})=>part.text).join('');
    throw new Error(`Célula XLSX inválida em ${where}.`);
  }
  if(typeof value==='number')return numberToPtBr(value);
  return String(value??'');
}

/** Número e data com link saem sem a URL, para a coluna continuar deles; o texto a leva junto. */
function linkText(content:unknown,url:string,where:string):string {
  const text=valueText(content,where);
  const alone=!text||text===url||typeof content==='number'||content instanceof Date;
  return alone?text:`${text} (${url})`;
}

/** Mesmos limites do leitor `.xls` do núcleo: arquivo e células da pasta inteira. */
const MAX_BYTES=8*1024*1024;const MAX_CELLS=2_000_000;

/** Lê todas as abas de um XLSX, em ordem, como grade densa de textos. */
export async function readXlsxWorkbook(bytes:ArrayBuffer):Promise<RuntimeWorkbook> {
  if(bytes.byteLength>MAX_BYTES)throw new Error('Arquivo XLSX recusado: o arquivo excede 8 MiB.');
  const {Workbook}=await import('exceljs');const workbook=new Workbook();
  keepNumbers(workbook);await workbook.xlsx.load(bytes);
  const cells=workbook.worksheets.reduce((total,sheet)=>total+sheet.rowCount*sheet.columnCount,0);
  if(cells>MAX_CELLS)throw new Error('Arquivo XLSX recusado: o conteúdo excede o limite de células da importação.');
  const sheets=workbook.worksheets.map(sheet=>{
    const rows:string[][]=[];
    for(let row=1;row<=sheet.rowCount;row++){
      const cells:string[]=[];
      for(let column=1;column<=sheet.columnCount;column++)cells.push(valueText(cellValue(sheet.getRow(row).getCell(column)),`${sheet.name}, linha ${row}, coluna ${column}`).trim());
      rows.push(cells);
    }
    return {name:sheet.name,rows};
  });
  if(!sheets.length)throw new Error('Planilha vazia.');
  return {sheets};
}

const blank=(cells:readonly string[])=>cells.every(cell=>!cell.trim());

/** Índice da primeira linha não vazia, onde o cabeçalho está quando nada indica outra linha. */
export function firstFilledRow(rows:readonly (readonly string[])[]):number {
  return Math.max(0,rows.findIndex(row=>!blank(row)));
}

/** Quantidade de linhas com conteúdo, mostrada na escolha da aba. */
export const filledRows=(rows:readonly (readonly string[])[])=>rows.filter(row=>!blank(row)).length;

function columnLetter(index:number):string {
  let letter='';for(let n=index+1;n>0;n=Math.floor((n-1)/26))letter=String.fromCharCode(65+((n-1)%26))+letter;
  return letter;
}

/**
 * Recorta a tabela a partir da linha de cabeçalho: colunas inteiramente vazias (como a coluna A
 * que outros programas deixam em branco) e linhas em branco saem; cabeçalho vazio com dados recebe o nome da coluna.
 */
export function sheetTable(rows:readonly (readonly string[])[],headerRow:number):SheetTable {
  const header=rows[headerRow]??[];const data=rows.slice(headerRow+1).filter(row=>!blank(row));
  const width=Math.max(header.length,...data.map(row=>row.length));
  const kept=[...Array(width).keys()].filter(column=>(header[column]??'').trim()||data.some(row=>(row[column]??'').trim()));
  const headers=kept.map(column=>(header[column]??'').trim()||`Coluna ${columnLetter(column)}`);
  if(new Set(headers).size!==headers.length)throw new Error('Cabeçalhos repetidos na aba escolhida.');
  return {headers,rows:data.map(row=>kept.map(column=>(row[column]??'').trim()))};
}

/** Linhas no CSV com ponto e vírgula, todas as células entre aspas, que o núcleo lê. */
export function rowsCsv(rows:readonly (readonly string[])[]):string {
  return rows.map(row=>row.map(text=>`"${text.replaceAll('"','""')}"`).join(';')).join('\n');
}
export const tableCsv=(table:SheetTable)=>rowsCsv([table.headers,...table.rows]);

export async function sha256Hex(bytes:ArrayBuffer):Promise<string> {
  const digest=await crypto.subtle.digest('SHA-256',bytes);
  return [...new Uint8Array(digest)].map(byte=>byte.toString(16).padStart(2,'0')).join('');
}
