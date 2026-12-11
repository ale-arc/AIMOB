import type {Workbook} from 'exceljs';

/**
 * Adaptação do `exceljs` 4.4.0 para que o XLSX decida data pela regra do leitor `.xls` do núcleo
 * (`aimob-core`, `workbook/xls/number_format.rs`). A biblioteca apaga as `\` ao ler o formato,
 * toma por data qualquer letra de data que sobre e converte o número já na carga, sem volta
 * exata. Depende de internos dela, cobertos pelos testes.
 */
type NumFmtNode={attributes:{formatCode:string}};
type NumFmtParser={parseOpen:(node:NumFmtNode)=>boolean;model:{formatCode:string}};
type StyleModels={getStyleModel:(id:number)=>{numFmt?:string}|null;map:{numFmts:{childXform:NumFmtParser}}};
type CellModel={styleId?:number;value?:unknown;result?:unknown};
type WorkbookModel={styles?:StyleModels;properties?:{date1904?:boolean};worksheets?:{rows:{cells:CellModel[]}[]}[]};
type XlsxInternals={
  prepareModel:(model:WorkbookModel,options:object)=>void;
  reconcile:(model:WorkbookModel,options:unknown)=>void;
};

/** Trechos literais de um formato: entre aspas, entre colchetes e o caractere após `\`, `_` ou `*`. */
const LITERAL=/"[^"]*"?|\[[^\]]*\]?|[\\_*][\s\S]/g;
const isDateCode=(code:string)=>/[ymdhs]/i.test(code.replace(LITERAL,''));

const patched=new WeakSet<NumFmtParser>();

/** Faz o parser de formatos da biblioteca guardar o código como está no arquivo. */
function keepFormatCodes(workbook:Workbook,xlsx:XlsxInternals):void {
  // O parser não é exportado: um modelo preparado para escrita dá acesso a ele.
  const model=workbook.model as unknown as {styles?:StyleModels};
  xlsx.prepareModel(model,{});
  const parser:NumFmtParser=Object.getPrototypeOf(model.styles!.map.numFmts.childXform);
  if(patched.has(parser))return;
  const {parseOpen}=parser;
  parser.parseOpen=function(this:NumFmtParser,node){
    const matched=parseOpen.call(this,node);
    if(matched)this.model.formatCode=node.attributes.formatCode;
    return matched;
  };
  patched.add(parser);
}

/**
 * Entrega à biblioteca só a decisão, num código que ela reconhece: o `isDateFmt` dela também
 * ignora maiúsculas como em `YYYY`, e a leitura usa apenas o valor da célula.
 */
function decideDates(styles:StyleModels):void {
  const getStyleModel=styles.getStyleModel.bind(styles);
  styles.getStyleModel=id=>{
    const style=getStyleModel(id);
    if(style?.numFmt)style.numFmt=isDateCode(style.numFmt)?'yyyy-mm-dd':'General';
    return style;
  };
}

const DAY_MILLISECONDS=86_400_000;
/** Número de série de 1970-01-01 no sistema de datas de 1900. */
const UNIX_EPOCH_SERIAL=25_569;
/** Dias entre os sistemas de datas de 1900 e de 1904. */
const SYSTEM_1904_OFFSET=1_462;
const LAST_YEAR=9_999;

/** O número de série cai na faixa de datas do Excel, pela mesma conta da biblioteca e do núcleo. */
function isDateSerial(serial:number,date1904:boolean):boolean {
  if(!Number.isFinite(serial)||serial<0)return false;
  const epoch=UNIX_EPOCH_SERIAL-(date1904?SYSTEM_1904_OFFSET:0);
  return new Date(Math.round((serial-epoch)*DAY_MILLISECONDS)).getUTCFullYear()<=LAST_YEAR;
}

/**
 * A biblioteca converte em data o número e o resultado de qualquer fórmula em célula com formato
 * de data: texto, lógico ou erro viram data inválida ou errada, e o número fora da faixa de datas
 * do Excel, data inválida ou de ano acima de 9999. Sem o estilo, o conteúdo fica como está.
 */
function keepNonDates({worksheets=[],properties}:WorkbookModel):void {
  const date1904=properties?.date1904===true;
  for(const {rows} of worksheets)for(const {cells} of rows)for(const cell of cells){
    const content=cell.result!==undefined?cell.result:cell.value;
    if(cell.result!==undefined&&typeof content!=='number')delete cell.styleId;
    else if(typeof content==='number'&&!isDateSerial(content,date1904))delete cell.styleId;
  }
}

/** Prepara a pasta, ainda vazia, para que só formato de data transforme número em data na carga. */
export function keepNumbers(workbook:Workbook):void {
  const xlsx=workbook.xlsx as unknown as XlsxInternals;
  keepFormatCodes(workbook,xlsx);
  const reconcile=xlsx.reconcile.bind(xlsx);
  xlsx.reconcile=(model,options)=>{
    if(model.styles)decideDates(model.styles);
    keepNonDates(model);
    reconcile(model,options);
  };
}
