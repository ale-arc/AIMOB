import {describe,it,expect} from 'bun:test';
import type {RuntimeDocument} from '@aimob/contracts';
import {newDocument} from './document';
import {mappingColumns,suggestMapping} from './import-mapping';
import {sheetTable,tableCsv} from './workbook';

const withText=():RuntimeDocument=>({...newDocument(),variables:[...newDocument().variables,{key:'bairro',label:'Bairro',unit:'',representation:'text'}]});

describe('Recorte da tabela',()=>{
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
