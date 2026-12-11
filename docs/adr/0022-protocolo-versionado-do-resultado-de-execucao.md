# ADR 0022: protocolo versionado do resultado de execução

- Status: Accepted
- Data: 2026-08-26
- Escopo: AIMOB Urbano, seam de execução NestJS-Python e contratos de resultado dos métodos

## Contexto

A ADR 0005 §5 estabelece que `Record<string, unknown>` pode existir apenas dentro
de um adapter de serialização e nunca como a interface aprendida pelos módulos
ou testes. A §12 rejeita explicitamente "contratos TypeScript/Python duplicados
manualmente: admitiriam drift silencioso entre cálculo, enquadramento e laudo".

Até aqui, duas coisas aconteciam nas verticais de método:

1. A corrida persistida (`model_runs.result` e `factor_treatment_runs.result`)
   publicava o resultado como documento opaco `Record<string, unknown>`.
2. O frontend reescrevia à mão, em `snake_case`, a saída de cada motor —
   centenas de linhas de tipagem que envelheciam sozinhas e sem garantia de
   sincronia com o Python.

A vertical de fatores ([#133](https://github.com/ale-arc/aimob-privado/issues/133))
seguiu esse mesmo formato deliberadamente, para não inventar um terceiro padrão:
o resultado viajava opaco e a leitura passava por uma guarda estreita que
conferia só os campos que a jornada lia, recusando com a razão em vez de
derrubar a tela. A guarda existia justamente porque não havia schema — ela era
sintoma declarado, não solução.

A decisão foi tomada em sessão síncrona de wayfinding (grilling + domain modeling)
na issue [Decidir o protocolo versionado do resultado de execução](https://github.com/ale-arc/aimob-privado/issues/299).

## Decisão

1. **Schema neutro como fonte única da verdade.** O protocolo versionado do
   resultado vive em `protocols/method-execution/<protocolVersion>/methods/<methodCode>/result.schema.json`
   como JSON Schema neutro (Draft 2020-12). Nenhum dos runtimes (TypeScript ou
   Python) é autoridade sobre o outro; os schemas de runtime (Zod em
   `packages/contracts` e Pydantic em `services/analytics`) derivam e
   satisfazem a mesma especificação neutra.
2. **Referência selada no Contrato de Assurance (ADR 0007).** O
   `MethodAssuranceContract` passa a declarar o campo `resultSchemaRef`
   contendo `ref` e `hash` SHA-256 do schema de resultado neutro. A integridade
   estrutural da saída do método passa a compor formalmente o `contractHash` que
   trava a execução.
3. **Prova de equivalência por vetores de conformidade estrutural.** A paridade
   de interpretação entre runtimes é provada por fixtures em
   `protocols/method-execution/<protocolVersion>/fixtures/`, contendo casos
   válidos (completos e com campos nulos/indisponíveis da ADR 0007 / #89) e casos
   inválidos (tipos incorretos, campos ausentes, violação de domínios). As
   suítes de teste dos dois runtimes (`pytest` e `bun/vitest`) validam
   obrigatoriamente esses vetores contra seus respectivos parsers, quebrando o CI
   em caso de divergência.
4. **Preservação imutável de resultados históricos.** Corridas persistidas
   anteriormente sob a forma opaca são preservadas sem migração destrutiva no
   banco de dados (`CONTEXT.md`: "Reescrever o selo de linha antiga para que ela
   volte a conferir seria lavar conteúdo que ninguém pode mais verificar"). A
   camada de leitura tipada valida os resultados; se forem conformes, tipa
   normalmente; se divergirem do schema novo, trata-os como registros históricos
   sob protocolo superado (`superseded_seal`), sem derrubar a tela.
5. **Estabilidade da identidade da execução (ADR 0006).** O `executionId`
   permanece inalterado, derivado de `appraisalId | revision | draftHash | datasetSnapshotHash | engineVersion`.
   O `protocolVersion` é transportado no envelope do comando e no resultado, e o
   `contractHash` assegura que versões novas de schema produzam contratos e
   identidades de governança distintos.
6. **Migração vertical incremental.** A migração é realizada vertical por
   vertical:
   - **Fase 1**: A vertical de tratamento por fatores ([#300](https://github.com/ale-arc/aimob-privado/issues/300))
     é migrada primeiro ponta a ponta (motor, API, contratos e tela), removendo a
     guarda provisória de leitura.
   - **Fase 2**: Abertura e execução de tickets no backlog para migrar a
     regressão linear comparativa (`direct_comparative_linear`) e a busca
     combinatória de modelos (`model_search`).

## Alternativas consideradas e recusadas

- **TypeScript ou Pydantic como autoridade primária com codegen cruzado:**
  Acoplaria o build de um runtime à ferramenta do outro e criaria assimetria na
  governança do protocolo.
- **Validação dinâmica em tempo de execução via interpretador `jsonschema`:**
  Adicionaria overhead computacional desnecessário em tempo de execução quando
  Zod e Pydantic compilados com testes de conformidade estrutural oferecem a
  mesma garantia com desempenho nativo.
- **Backfill SQL / mutação de resultados persistidos:**
  Viola o princípio fundamental de imutabilidade de dados de auditoria e
  governança do AIMOB.

## Consequências

- Os espelhos manuais de tipagem em `apps/web/` são progressivamente eliminados,
  sendo substituídos pelos tipos canônicos exportados por `@aimob/contracts`.
- A guarda provisória de leitura na vertical de fatores é desativada na #300,
  sendo absorvida pelo schema tipado.
- Mudanças futuras na estrutura de resultado exigirão versão nova do protocolo,
  atualização das fixtures e bump no contrato de assurance.
- O CI torna-se o guardião formal contra drift silencioso entre Python e
  TypeScript para saídas de métodos.
