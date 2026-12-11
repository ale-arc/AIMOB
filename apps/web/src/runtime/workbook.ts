
/** Tabela extraída de uma aba: cabeçalhos únicos e linhas de dados não vazias. */
export type SheetTable={headers:string[];rows:string[][]};

/** Texto para comparar cabeçalhos: sem acentos, espaços colapsados e em minúsculas. */
export const normalized=(text:string)=>text.normalize('NFD').replace(/[̀-ͯ]/g,'').replace(/\s+/g,' ').trim().toLowerCase();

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
