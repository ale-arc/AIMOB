# Domain Docs

## Antes de explorar o código

Leia, quando existirem:

- `CONTEXT.md` na raiz;
- `CONTEXT-MAP.md` na raiz, caso exista;
- ADRs em `docs/adr/` que afetem a área em análise.

Se esses arquivos não existirem, prossiga silenciosamente. A skill de modelagem de domínio os cria quando houver decisões ou vocabulário a registrar.

## Estrutura adotada

Single-context:

/
├── CONTEXT.md
├── docs/adr/
└── apps/, crates/, packages/

## Vocabulário e ADRs

Use o vocabulário definido em `CONTEXT.md` em issues, propostas, hipóteses e testes. Quando uma decisão proposta contrariar uma ADR existente, explicite o conflito em vez de substituí-la silenciosamente.
