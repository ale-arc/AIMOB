# ADR 0054: Forma canônica dos números na árvore de assurance e regra de hash das referências externas

- Status: Accepted
- Data: 2026-12-12
- Escopo: árvore `assurance/`, conferência de selo no motor e testes de manifesto nos dois runtimes

## Contexto

A [#78](https://github.com/ale-arc/AIMOB/issues/78) passou a recalcular os hashes da árvore em Rust e em TypeScript e achou dois problemas ([#118](https://github.com/ale-arc/AIMOB/issues/118)):

- **Duas escritas do mesmo número.** Os casos dourados foram selados na forma do JavaScript (`5000.0` vira `5000`). O `canonical_json` do motor mantém `5000.0`, e `Policy::resolve` conferia a política com ele. Uma política com `2.0` seria recusada pelo motor e aceita pelo TypeScript.
- **Referências externas sem conferência.** Três referências de contratos para arquivos fora da árvore não eram conferidas por código nenhum, e cada uma usava uma regra de hash sem dizer qual.

## Decisão

1. **A árvore usa a forma do ECMAScript.** O selo de todo documento de `assurance/`, e de toda política estatística, cobre o JSON compacto, com chaves em ordem de bytes UTF-8 e números na forma do `Number.prototype.toString`, a mesma do RFC 8785. Todo número é lido como `f64`, inclusive o inteiro. É a forma com que a árvore já foi selada: nenhum hash registrado muda.
2. **O motor ganha uma função própria.** `aimob_engine::assurance::assurance_hash` implementa essa forma, com nome distinto do `canonical_hash` para uma não ser trocada pela outra. `Policy::resolve` e a conferência dos documentos de suporte multivariado passam a usá-la.
3. **O `canonical::canonical_json` não muda.** Os hashes dos registros gravados dependem dele. Como na [ADR 0021](0021-duas-ordens-de-canonicalizacao.md), as duas formas coexistem, e quem consome escolhe pela família de hash que alimenta.
4. **A referência externa declara a regra.** Uma referência para fora da árvore leva `ref`, `hash` e `hashRule`: `bytes` (SHA-256 dos bytes do arquivo) ou `canonical` (SHA-256 da forma do item 1). Os testes de Rust e de TypeScript recalculam pela regra declarada, e um contrato vigente sem regra conhecida reprova. A exceção é a referência que traz `version` e nenhum hash, para arquivo vivo. A única é `referenceCampaign`: a política da campanha (`test/reference/linear-policy.v1.json`) muda no lugar a cada ampliação da campanha, e o que qualifica o teste é o oráculo serial, que tem hash. O conteúdo dela não é conferido por esta árvore.
5. **A regra entra em versões novas dos contratos.** `direct_comparative_factors@1.2.0` e `direct_comparative_linear@1.3.0` só acrescentam a regra; no segundo, o par `serialOracleRef`/`serialOracleSha256` vira o objeto `serialOracle`. As versões anteriores ficam como estão, porque documento selado não é reescrito ([ADR 0007](0007-contrato-de-assurance-como-dado-verificado.md)). Como não declaram a regra, suas referências externas não são conferidas.

## Consequências

- Uma política com inteiro escrito como `2.0` é aceita pelos dois runtimes. Os dois leem os mesmos casos em `test/fixtures/assurance/`.
- `Policy::resolve` também relê execuções gravadas. O produto só grava a política de referência, cujo hash é igual nas duas formas, então nenhuma execução gravada passa a ser recusada. Uma política personalizada selada fora do produto pela forma antiga, com número que as duas escrevem diferente, precisa ser selada de novo.
- O motor aceita o envelope de fatores com o contrato 1.2.0, além do 1.0.0 e do 1.1.0.
- Alterar um dos três arquivos referenciados pede versão nova do arquivo e do contrato que o sela.
