import {afterEach,describe,expect,it} from 'bun:test';
import {appendFileSync,cpSync,mkdtempSync,readFileSync,rmSync,writeFileSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import {assuranceDocumentHash,canonicalJson,sealField,verifyAssuranceTree} from './assurance-manifest.js';

const repository=join(import.meta.dir,'..','..','..');
const tree=join(repository,'assurance');
const fixtures=join(repository,'test','fixtures','assurance');
// Os arquivos fora da árvore que os contratos selam com regra declarada, com a regra e os contratos de
// cada um. Contrato superado que declara a regra continua conferido.
const factors='method-contract:direct_comparative_factors@1.2.0';
const supersededLinear='method-contract:direct_comparative_linear@1.3.0';
const linear='method-contract:direct_comparative_linear@1.4.0';
const external=[
  [[factors],'protocols/method-execution/1.0.0/methods/direct_comparative_factors/result.schema.json','bytes'],
  [[supersededLinear,linear],'protocols/urban-linear-diagnostics/1.1.0.json','canonical'],
  [[linear],'protocols/urban-inference-review/1.1.0.json','canonical'],
  [[supersededLinear,linear],'test/reference/serial.v1.json','bytes'],
] as const;
// Copiar a árvore passa dos 5 s padrão quando o gate roda as trilhas Rust ao lado.
const diskTimeout=30_000;
const copies:string[]=[];
// Copia a árvore e os arquivos que ela referencia, na mesma posição relativa do repositório.
const copy=()=>{
  const base=mkdtempSync(join(tmpdir(),'aimob-assurance-'));
  copies.push(base);
  const root=join(base,'assurance');
  cpSync(tree,root,{recursive:true});
  for(const [,ref] of external) cpSync(join(repository,ref),join(base,ref));
  return root;
};
afterEach(()=>{for(const root of copies.splice(0)) rmSync(root,{recursive:true,force:true});});

const readJson=(path:string)=>JSON.parse(readFileSync(path,'utf8')) as Record<string,unknown>;
const writeJson=(path:string,value:unknown)=>writeFileSync(path,`${JSON.stringify(value,null,2)}\n`);
// Edita um byte do texto: o primeiro caractere do título, que todo documento da árvore tem.
const editOneByte=(path:string)=>{
  const text=readFileSync(path,'utf8');
  const at=text.indexOf('"title": "')+'"title": "'.length;
  expect(at).toBeGreaterThan(10);
  writeFileSync(path,text.slice(0,at)+(text[at]==='X'?'Y':'X')+text.slice(at+1));
};
// Muda o documento e o sela de novo, no arquivo e no manifesto: sobra só o defeito plantado.
const reseal=(root:string,key:string,change:(document:Record<string,unknown>)=>void)=>{
  const manifest=readJson(join(root,'manifest.json')) as {entries:Record<string,{path:string;documentHash:string}>};
  const entry=manifest.entries[key]!;
  const path=join(root,entry.path);
  const document=readJson(path);
  change(document);
  const hash=assuranceDocumentHash(document);
  document[sealField(document)!]=hash;
  entry.documentHash=hash;
  writeJson(path,document);
  writeJson(join(root,'manifest.json'),manifest);
};

describe('Árvore de assurance (recálculo em TypeScript)',()=>{
  it('o hash canônico de toda entrada confere com o arquivo e com o manifesto, e toda referência resolve',()=>{
    expect(verifyAssuranceTree(tree)).toEqual([]);
  });

  it.each([
    ['method-contract:direct_comparative_linear@1.2.0','contracts/direct_comparative_linear/1.2.0.json'],
    ['golden-cases:direct_comparative_linear@1.1.0','golden/direct_comparative_linear/1.1.0.json'],
    ['method-invariants:direct_comparative_factors@1.1.0','invariants/direct_comparative_factors/1.1.0.json'],
    ['statistical-policy@1.2.0','policies/statistical-policy/1.2.0.json'],
  ])('um byte editado em %s quebra a verificação',(key,path)=>{
    const root=copy();
    editOneByte(join(root,path));
    expect(verifyAssuranceTree(root).some(error=>error.startsWith(`${key}: hash`))).toBe(true);
  },diskTimeout);

  it('referência a arquivo fora do manifesto falha, mesmo com o documento selado de novo',()=>{
    const root=copy();
    reseal(root,'method-contract:direct_comparative_linear@1.2.0',document=>{
      (document['goldenCasesRef'] as {ref:string}).ref='golden/direct_comparative_linear/9.9.9.json';
    });
    expect(verifyAssuranceTree(root)).toEqual([
      'method-contract:direct_comparative_linear@1.2.0: referência golden/direct_comparative_linear/9.9.9.json não é entrada do manifesto',
    ]);
  },diskTimeout);

  it('referência com hash diferente do registrado falha',()=>{
    const root=copy();
    reseal(root,'method-contract:direct_comparative_factors@1.1.0',document=>{
      (document['oracleOrInvariantsRef'] as {hash:string}).hash='0'.repeat(64);
    });
    expect(verifyAssuranceTree(root)).toEqual([
      'method-contract:direct_comparative_factors@1.1.0: referência invariants/direct_comparative_factors/1.1.0.json com hash divergente do manifesto',
    ]);
  },diskTimeout);

  it('política referenciada com hash divergente falha',()=>{
    const root=copy();
    reseal(root,'method-contract:direct_comparative_linear@1.1.0',document=>{
      (document['policyRef'] as {policyHash:string}).policyHash='0'.repeat(64);
    });
    expect(verifyAssuranceTree(root)).toEqual([
      'method-contract:direct_comparative_linear@1.1.0: referência statistical-policy@1.1.0 com hash divergente do manifesto',
    ]);
  },diskTimeout);

  it('supersessão para entrada inexistente ou sem reciprocidade falha',()=>{
    const root=copy();
    const manifest=readJson(join(root,'manifest.json')) as {entries:Record<string,{supersededBy:string|null}>};
    manifest.entries['statistical-policy@1.2.0']!.supersededBy='statistical-policy@9.9.9';
    writeJson(join(root,'manifest.json'),manifest);
    expect(verifyAssuranceTree(root)).toEqual([
      'statistical-policy@1.2.0: supersededBy statistical-policy@9.9.9 não é entrada do manifesto',
    ]);
  },diskTimeout);

  it.each(external)('%j: alterar %s reprova pela regra %s',(keys,ref,rule)=>{
    const root=copy();
    const path=join(root,'..',ref);
    writeJson(path,{...readJson(path),alterado:true});
    expect(verifyAssuranceTree(root)).toEqual(keys.map(key=>`${key}: referência ${ref} com hash divergente do arquivo pela regra ${rule}`));
  },diskTimeout);

  it('a regra bytes sela o texto e a canonical só o conteúdo',()=>{
    const root=copy();
    for(const [,ref] of external) appendFileSync(join(root,'..',ref),'\n');
    expect(verifyAssuranceTree(root)).toEqual(external.filter(([,,rule])=>rule==='bytes')
      .flatMap(([keys,ref])=>keys.map(key=>`${key}: referência ${ref} com hash divergente do arquivo pela regra bytes`)));
  },diskTimeout);

  it.each(external)('%j: %s ausente reprova',(keys,ref,rule)=>{
    const root=copy();
    rmSync(join(root,'..',ref));
    expect(verifyAssuranceTree(root)).toEqual(keys.map(key=>`${key}: referência ${ref} não recalculável pela regra ${rule}`));
  },diskTimeout);

  it.each([[undefined,true],[undefined,false],['sha1',true],['toString',true]] as const)('contrato vigente com regra de hash %p em referência externa (hash presente: %p) reprova',(rule,hash)=>{
    const root=copy();
    reseal(root,factors,document=>{
      const reference=document['resultSchemaRef'] as {hash?:string;hashRule?:string};
      if(!hash) delete reference.hash;
      if(rule===undefined) delete reference.hashRule;
      else reference.hashRule=rule;
    });
    expect(verifyAssuranceTree(root)).toEqual([`${factors}: referência ${external[0][1]} sem regra de hash (bytes ou canonical)`]);
  },diskTimeout);

  it('escreve os números na forma canônica da ADR 0054',()=>{
    const cases=JSON.parse(readFileSync(join(fixtures,'canonical-numbers.json'),'utf8')) as {literal:string;canonical:string}[];
    expect(cases.map(({literal})=>canonicalJson(JSON.parse(literal)))).toEqual(cases.map(({canonical})=>canonical));
  });

  it('aceita a política com inteiro escrito como 2.0, a mesma que o motor aceita',()=>{
    const text=readFileSync(join(fixtures,'custom-policy-integral-float.json'),'utf8');
    expect(text).toContain('"value": 2.0');
    const policy=JSON.parse(text) as Record<string,unknown>;
    expect(assuranceDocumentHash(policy)).toBe(policy['policyHash'] as string);
  });
});
