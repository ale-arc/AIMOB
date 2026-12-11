# Árvore de assurance

Documentos que o produto trata como **dado verificado**, não como código: cada um
é JSON versionado, selado por hash SHA-256 na forma canônica e registrado em
`manifest.json`. Os dois runtimes — Python (`aimob_analytics`) e TypeScript —
recalculam o hash de forma independente; divergência entre arquivo, hash embutido
e manifesto quebra o build.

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

O hash cobre o documento inteiro **menos** o próprio campo de hash, na forma
canônica (UTF-8 compacto, chaves em ordem de bytes). Ao editar um documento,
recalcule com `policy_document_hash` e atualize a entrada do manifesto — os
testes dos dois runtimes recusam qualquer divergência.
