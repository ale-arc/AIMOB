# ADR 0012: o payload enfileirado é o request do motor

- Status: Accepted
- Data: 2026-08-14
- Escopo: AIMOB Urbano, payload do trabalho enfileirado da busca controlada e da regressão

## Contexto

`ModelSearchRequest` e `RegressionRequest` declaram `extra="forbid"`: campo
desconhecido é recusado, nunca ignorado em silêncio. Os dois compiladores da API,
porém, montavam um payload maior que esses modelos.

Na busca viajavam `draft_revision`, `draft_hash`, `element_ids`,
`variable_definitions` e `dependent_variable_definition` — cinco chaves que
`ModelSearchRequest` não declara. Na regressão viajavam `draft_revision`,
`draft_hash`, `subject_property` e, quando havia seleção profissional,
`candidate_selection` — nenhuma delas declarada por `RegressionRequest`. O
payload não passava por filtro algum: o repositório grava `input.payload`
verbatim em `background_jobs.payload` e o `dispatch_job` o valida direto contra o
modelo do motor. Todo trabalho enfileirado das duas verticais falhava na
validação do worker antes de calcular qualquer coisa.

Os dois envelopes puderam divergir em silêncio porque nenhum teste cruzava o
payload realmente compilado com o modelo de request do motor: os testes da API
conferiam o payload contra si mesmo e os do worker montavam payloads mínimos
escritos à mão.

A decisão foi tomada na issue [O envelope do payload compilado que o motor
recusa](https://github.com/ale-arc/aimob-privado/issues/292).

## Decisão

1. **O payload enfileirado é o request do motor e nada além dele.** O adaptador
   de serialização entre a execução compilada e o trabalho (ADR 0005 §5)
   traduz o que o motor consome; ele não acrescenta. Quem cede é o payload, não
   o envelope fechado do motor.
2. **Proveniência e decisão profissional ficam onde já vivem.** `draft_revision`
   e `draft_hash` são colunas de `model_runs` e do comando persistido em
   `method_execution_commands`, que guarda o comando íntegro (ADR 0006 §6);
   `candidate_selection` vive nos `parameters` da corrida e é conferida contra a
   busca gravada pelo serviço, que é a autoridade de estado. `subject_property`
   era redundante com `projections[0]`, que já carrega identificador,
   designação e valores do avaliando. As declarações técnicas da busca
   permanecem nos `parameters`: a busca as usa para julgar a forma, o motor da
   busca não as consome.
3. **Os dois lados não podem voltar a divergir em silêncio.** O vetor
   compartilhado `test/fixtures/engine-request-payloads.json` é gravado pelo
   teste da API a partir dos compiladores reais e validado, do outro lado, pelo
   teste do worker — que atravessa o mesmo `dispatch_job` até o resultado.
   A cobertura é conferida contra `ANALYTICS_ENGINES`, a tabela real do
   despacho: motor que passe a receber payload compilado sem vetor próprio
   reprova. Mudar um compilador sem passar pelos dois lados quebra a suíte.
4. **O efeito sobre o `input_hash` é decidido, não sofrido.** O payload mudou,
   logo o `input_hash` de corridas novas muda. Isso não toca a identidade da
   execução da ADR 0006 — `executionId` é derivado de
   `appraisalId | revision | draftHash | datasetSnapshotHash | engineVersion` —
   nem o `inputHash` do comando, calculado sobre o comando compilado. Nenhum
   reuso, índice ou idempotência é chaveado por `model_runs.input_hash` ou
   `background_jobs.payload_hash`: eles são o fingerprint do insumo do motor, e
   as linhas já gravadas conservam o valor que tiveram. A consequência aceita é
   que duas corridas de revisões diferentes do mesmo rascunho, sobre a mesma
   amostra e o mesmo modelo, passam a compartilhar esse fingerprint — que é
   exatamente o que ele agora afirma: mesmo insumo de cálculo. O que as
   distingue continua nas colunas de proveniência e no `executionId`.

## Alternativa considerada e recusada

Declarar os campos de proveniência nos modelos de request resolveria a validação
com uma linha em cada modelo, mas colocaria a revisão do rascunho dentro do
`input_hash` que o próprio motor calcula sobre o request. Esse hash é o que
prende a **invariante de atualidade** das sugestões de saneamento: um salto de
revisão que não tocasse a amostra tornaria obsoleta uma sugestão ainda vigente.
O motor passaria a distinguir execuções por um dado que ele não consome.

## Consequências

- A busca controlada e a regressão voltam a atravessar a fila: o fluxo de fumaça
  comparativo pode alcançar `completed` nas duas corridas.
- Nenhum resultado histórico é reescrito. Enquanto o envelope divergia, nenhum
  trabalho destas duas verticais passou da validação, então o `input_hash` que
  muda é o de corridas que falhavam.
- O worker continua sem desembrulhar payload de analytics: o único caminho com
  envelope de método é o tratamento por fatores, que carrega o contrato por hash
  (ADR 0007).
- Acrescentar um insumo ao motor passa a ser mudança dos dois lados, e é assim
  que ela fica visível.
