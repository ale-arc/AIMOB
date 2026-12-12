# Árvore de assurance

Documentos que o produto trata como **dado verificado**, não como código: cada um
é JSON versionado, selado por hash SHA-256 na forma canônica e registrado em
`manifest.json`. Os dois runtimes — Rust
(`crates/aimob-engine/tests/assurance_manifest.rs`) e TypeScript
(`packages/contracts/test/assurance-manifest.spec.ts`) — recalculam o hash de
cada entrada de forma independente; divergência entre arquivo, hash embutido e
manifesto, ou referência entre entradas que não resolve, quebra o build.

## Conteúdo

- `policies/statistical-policy/<versão>.json` — **política estatística**
  (ADR 0008). Limiares de classificação, alerta e triagem que a NBR 14653-2 não
  prescreve: são prática consagrada, e cada entrada declara a fonte na literatura
  ou se assume como prática sem autoria única atribuível. Nenhum documento desta
  árvore atribui à norma o que a norma não prescreve — o que a NBR prescreve vive
  em `normative/profiles/`, com `referenceId` citando a cláusula.

- `contracts/<método>/<versão>.json` — **contrato de assurance** (ADR 0007). O
  que o método promete e como a promessa é verificada: domínio de validade,
  unidades e transformações, precondições e cenários de falha nomeando o gate
  real que os impõe ou os detecta, diagnósticos obrigatórios no vocabulário 1:1
  das famílias do motor — com as que só aparecem sob condição declaradas à parte,
  para que exigi-las não bloqueie execução em que nada deu errado —, refs dourado
  e de invariantes pelo hash real dos arquivos, e as tolerâncias de comparação
  dourada. Nenhuma referência sem hash verificável: carregar o contrato é
  verificar a cadeia inteira.
- `golden/<método>/<versão>.json` — **casos dourados** (ADR 0007). Entrada,
  saída esperada e a fórmula fechada que a produziu. A proveniência de cada
  valor esperado é matematicamente independente do motor que ele verifica: nenhum
  foi obtido executando o motor, que é como um caso dourado deixa de poder
  discordar do código.
- `invariants/<método>/<versão>.json` — **invariantes operacionais** (ADR 0007).
  Cada um com `id`, escopo, enunciado e definição verificável. O `id` é provado
  por um teste de propriedade no runtime do seu escopo — `engine` no Python,
  `result_payload` no TypeScript — e um teste de completude recusa invariante
  declarado sem implementação.

## Manifesto

`manifest.json` é a linhagem: cada entrada declara `kind`, `path`,
`documentHash` e a supersessão (`supersedes` / `supersededBy`). Mudança material
cria versão nova e marca a supersessão; documento referenciado nunca é reescrito.

A 1.0.0 do contrato do método comparativo linear foi reescrita uma única vez,
exceção documentada na ADR 0007: o hash que ela substituiu era fabricado e não
tinha referente persistido algum, logo não constituía linhagem. A exceção termina
ali — daquela versão em diante vale a regra sem ressalva.

## Fronteira com o motor

Limiar que classifica, alerta ou sinaliza → política. Constante matemática
(regra de Sturges) ou guarda computacional transparente (teto de termos do teste
de White, cujo pulo é sempre reportado) → motor, documentada em código.

## Como selar uma versão

O hash cobre o documento inteiro **menos** o próprio campo de selo
(`contractHash`, `documentHash` ou `policyHash`), na forma canônica: UTF-8
compacto, chaves em ordem de bytes e números na forma do ECMAScript, a do
RFC 8785 (`5000.0` vira `5000`, `1e-09` vira `1e-9`), como decidiu a
[ADR 0054](../docs/adr/0054-forma-canonica-da-arvore-de-assurance.md). No motor, é
`aimob_engine::assurance::assurance_hash`; o `canonical::canonical_hash` escreve
`5000.0`, sela os registros gravados e não serve para esta árvore. Ao editar um documento, recalcule com `assuranceDocumentHash`
(`packages/contracts/test/assurance-manifest.ts`) e atualize o selo do arquivo,
a entrada do manifesto e as referências de quem aponta para ele — os testes dos
dois runtimes recusam qualquer divergência.

O motor aceita toda versão do contrato de fatores que o manifesto registra. Uma
versão nova entra também em `PUBLISHED_CONTRACTS`
(`crates/aimob-engine/tests/factors_contract.rs`), que guarda o hash de cada uma
à parte do manifesto.

Os testes também conferem a cadeia: toda `ref` para `contracts/`, `golden/`,
`invariants/` ou `policies/` e todo `policyRef` apontam para uma entrada com o
hash certo, todo `extends` nomeia uma política registrada, e `supersedes` e
`supersededBy` são recíprocos.

Referência para fora da árvore (`protocols/`, `test/`) leva `ref`,
relativa à raiz do repositório, `hash` e a regra do hash em `hashRule`:

- `bytes`: SHA-256 dos bytes do arquivo. Reformatar o arquivo já o quebra.
- `canonical`: SHA-256 da forma canônica desta árvore. Só o conteúdo conta.

Os testes recalculam cada uma pela regra declarada, e contrato vigente sem regra
conhecida reprova. A exceção é o arquivo vivo que o contrato identifica por
`version`, sem hash: hoje, só a política da campanha de referência
(`referenceCampaign`), cujo conteúdo não é conferido. Versão superada anterior à ADR 0054 não declara a regra e não é
conferida.
