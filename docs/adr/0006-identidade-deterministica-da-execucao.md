# ADR 0006: identidade determinística da execução

- Status: Accepted
- Data: 2026-08-11
- Escopo: AIMOB Urbano, compilação e persistência do comando de execução do método comparativo linear

## Contexto

O `ComparativeLinearCompiler` já existia e já sabia recusar drift de rascunho,
contrato, perfil, avaliando e candidato — mas nada disso valia no caminho real.
O `ModelRunService` o invocava com `datasetSnapshotId` e `datasetSnapshotHash`
preenchidos com `'000…'`, descartava o retorno e engolia toda exceção num catch
vazio. O `MethodExecutionCommand` nunca era produzido em produção: as checagens
existiam apenas nos testes que as chamavam diretamente.

Três defeitos vinham juntos:

1. **Placeholder no lugar da amostra.** A identidade da execução era derivada
   de `appraisalId:revision:hash` do rascunho, sem o snapshot e sem a versão do
   motor. Duas execuções do mesmo rascunho em motores diferentes colidiriam na
   mesma identidade, e a semente — que não influencia cálculo algum (ADR 0007) —
   ainda figurava como insumo de identidade em versões anteriores da derivação.
2. **Autoridade duplicada.** As mesmas checagens de forma viviam no compilador
   e no serviço, com mensagens e rigor diferentes; e o serviço, que é quem
   alcança o banco, misturava-as com as checagens de estado persistido.
3. **Fallback de Y morto.** O compilador inventava uma variável dependente
   quando o rascunho não a trouxesse — um literal que nem satisfazia o
   `dependentVariableDefinitionSchema` e lançaria se alcançado.

A decisão foi tomada em sessão humana síncrona (grilling + domain modeling) na
issue [Religar o ComparativeLinearCompiler com falha fechada](https://github.com/ale-arc/aimob-privado/issues/87).

## Decisão

1. **Compilar de verdade, dentro da transação.** `createFromConfirmedDraft`
   materializa a amostra antes de preparar a corrida e entrega o snapshot real
   (id e hash) ao callback; o compilador produz o comando no caminho real e o
   catch vazio desaparece. Toda recusa propaga.
2. **Autoridade única por camadas.** O compilador é a autoridade sobre a forma e
   a consistência interna do comando, puro e sem I/O. O serviço valida contra
   estado persistido — hoje, a conferência do candidato selecionado contra a
   busca por modelos gravada — e nunca repete uma checagem de forma. Checagem de
   estado nunca entra no compilador.
3. **Y explícito no comando.** O fallback inline é removido: comando sem
   variável dependente declarada não compila. O comando carrega a definição
   dependente e as declarações técnicas inteiras — reproduzir sem recompilar
   exige as mesmas representações, níveis e limites que autorizaram cada valor.
   O `defaultDependentVariableDefinition` compartilhado permanece apenas na
   camada de rascunho/UI.
4. **Falha = rollback total + HTTP 400**, com a mensagem específica do drift.
   Tentativa rejeitada não é execução e não deixa registro: nem corrida, nem
   snapshot, nem comando. Erro inesperado segue 500.
5. **Identidade determinística.** `executionId` é o SHA-256 de
   `appraisalId | revision | draftHash | datasetSnapshotHash | engineVersion`.
   A `engineVersion` deixa de ser constante embutida no compilador e vira insumo
   declarado por quem manda executar. A semente não entra: o método é
   determinístico por construção (ADR 0007), e método estocástico futuro declara
   a sua no próprio contrato, onde ela tem referente.
6. **Comando persistido íntegro.** A tabela `method_execution_commands`
   (migração 054) é imutável e chaveada por `executionId`, guarda o comando
   inteiro em `jsonb` com seu `inputHash`, e a corrida a referencia. O comando
   completo é o que permite reproduzir e auditar sem recompilar. A persistência
   só entra agora porque o contrato virou dado verificado (ADR 0007): não se
   persiste promessa com hash fabricado.

## Consequências

- Um rascunho que não compila deixa de virar corrida enfileirada: o avaliador
  recebe 400 com a recusa específica, em vez de um trabalho que falharia no
  motor.
- Reexecutar o mesmo rascunho sobre a mesma amostra e o mesmo motor reencontra a
  identidade já gravada; trocar qualquer um dos três produz execução nova.
- O `ComparativeLinearCompiler` cresce em superfície de recusa e passa a ser o
  único lugar onde a forma do modelo é julgada — a duplicação com o
  `ModelRunService` deixa de existir, junto com o risco de as duas divergirem.
- A ref da política estatística ainda não entra no comando; ela é o próximo
  insumo declarado, na fronteira que a ADR 0008 já fixou.
