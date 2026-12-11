# ADR 0007: contrato de assurance como dado verificado

- Status: Accepted
- Data: 2026-08-11
- Escopo: AIMOB Urbano, contrato de assurance do método comparativo direto com inferência estatística linear

## Contexto

O contrato de assurance do método comparativo linear era literal TypeScript em
`packages/contracts/src/method-execution.ts`. Ele referenciava
`golden/direct_comparative_linear/1.0.0.json` e `invariants/…` — arquivos que
**não existiam no repositório** — por hashes fabricados (`a1b2c3d4…`,
`b2c3d4e5…`). Esses hashes entravam no `contractHash` que trava a execução: a
identidade da execução era selada contra uma promessa sem referente.

No mesmo caminho, o motor aceitava uma semente de reprodutibilidade
(`RegressionRequest.seed`, `ModelSearchRequest.seed`) que era hasheada, ecoada no
resultado e apresentada como garantia — e descartada sem influenciar cálculo
algum (`np.random.default_rng(request.seed)` cujo gerador nunca era usado; a
busca de modelos enumera candidatos deterministicamente via `itertools`).

O `CONTEXT.md` é explícito: referência sem hash verificável não satisfaz uma
promessa. Duas promessas estavam de pé sem nada por trás.

A decisão foi tomada em sessão humana síncrona na issue
[Tornar reais os casos dourados do contrato de assurance linear](https://github.com/ale-arc/aimob-privado/issues/88).

## Decisão

1. **O contrato vira dado.** Ele vive em
   `assurance/contracts/direct_comparative_linear/<versão>.json`, ao lado dos
   casos dourados (`assurance/golden/…`) e dos invariantes
   (`assurance/invariants/…`), todos selados por SHA-256 na forma canônica e
   registrados em `assurance/manifest.json` com `kind`, `path`, `documentHash` e
   supersessão. O `contentRef` do `MethodExecutionCommand` passa a apontar para
   arquivo que existe.
2. **Casos dourados 1.0.0 são os cinco casos de fórmula fechada** promovidos de
   `services/analytics/tests/test_regression_golden.py` a arquivo de dados
   (entrada, saída esperada e a fórmula que a produziu). A proveniência de cada
   valor esperado é matematicamente independente do motor que ele verifica — a
   regra vale contra a tautologia de derivar o esperado executando o próprio
   motor. Casos realistas ponta a ponta pertencem a uma versão futura.
3. **Verificação dual-runtime.** Python e TypeScript recalculam o SHA-256 dos
   três documentos de forma independente e recusam divergência entre arquivo,
   hash embutido e manifesto. O Python adicionalmente executa o motor contra as
   entradas douradas, comparando dentro das `tolerances` declaradas. Drift quebra
   o build dos dois lados, nunca de um só.
4. **Invariantes operacionais com identidade.** Cada invariante declara `id`,
   `scope`, enunciado e definição verificável. Cada `id` é provado por um teste
   de propriedade no runtime do seu escopo, e um teste de completude proíbe
   invariante declarado sem implementação — e implementação sem invariante
   declarado. Os três anteriores permanecem, reescritos em forma verificável, e
   entram três novos: o intervalo de confiança contém a estimativa pontual; o
   intervalo admissível é a interseção do campo de arbítrio com o de confiança;
   a projeção é determinística.
5. **A semente é removida por completo** — requisições do motor, comando e
   derivação do `executionId`. Confirmado no-op nos dois caminhos. Runs
   históricos que registraram semente permanecem como registro histórico, sem
   migração; a coluna `model_runs.seed` continua existindo para eles. Método
   futuro que seja estocástico declara a sua semente no próprio contrato, onde
   ela tem referente.
6. **A 1.0.0 é reescrita, exceção única e justificada.** Toda a árvore de
   assurance segue a regra de que documento referenciado nunca é reescrito:
   mudança material cria versão nova e marca a supersessão. Aqui a exceção se
   sustenta porque o `contractHash` fabricado **não constitui linhagem**: não há
   referente persistido algum: o comando de execução nunca foi persistido
   (a persistência é decisão da [#87](https://github.com/ale-arc/aimob-privado/issues/87)),
   nenhum `MethodExecution` gravado o cita e nenhuma evidência liberada o
   carrega. Reescrever não apaga história — não havia história. Bump para 1.1.0
   registraria supersessão de um documento que nunca existiu, o que seria a
   fabricação oposta. **A exceção termina aqui**: a partir da 1.0.0 real, toda
   mudança material do contrato cria versão nova.
7. **O conteúdo do contrato é declaração verificável.** `requiredDiagnostics`
   usa o vocabulário 1:1 das famílias que o motor computa — os códigos anteriores
   (`R2_CHECK`, `F_TEST_CHECK`, …) só existiam em testes. Famílias que o motor só
   emite quando a condição ocorre — a indisponibilidade numérica da
   [#89](https://github.com/ale-arc/aimob-privado/issues/89) é a primeira — entram em
   `conditionalDiagnostics`, separadas: exigi-las bloquearia como "diagnóstico
   obrigatório ausente" toda execução em que nada deu errado. A varredura que
   prova o 1:1 roda sobre execuções que exercem cada família, saudável e
   degenerada; rodá-la só sobre um caso saudável faria a asserção passar a vazio.
   `preconditions` e `failureScenarios` deixam de ser prosa solta e passam a
   nomear o gate real que os impõe ou os detecta: regra do perfil normativo por
   id, validação da requisição do motor, política estatística, família de
   diagnóstico ou cheque normativo. Cada gate nomeado é exercido — os cenários de
   falha contra o que o motor produz, as precondições de validação por
   contraexemplo que as viola, com teste de completude dos dois lados.
8. **As `tolerances` significam comparação dourada e nada mais** (ADR 0008):
   `relativeTolerance` e `absoluteTolerance`. `minR2` foi deletado sem
   substituto e `maxOutlierResidualStd` pertence à política estatística
   verificada por hash, onde já vive.

## Consequências

- O `contractHash` da 1.0.0 real congela somente após a
  [#90](https://github.com/ale-arc/aimob-privado/issues/90) definir o conteúdo de
  `tolerances` — o que a ADR 0008 fez, destravando este congelamento.
- A árvore `assurance/` passa a ter um leitor de manifesto único por runtime;
  política estatística e contrato entram pela mesma porta, com a mesma regra de
  linhagem.
- A imagem da API passa a montar `assurance/`, como os serviços Python já
  faziam: sem a árvore, a aplicação não sobe — o contrato não tem literal para
  onde recuar.
- O adaptador do dossiê do motor para `ExecutionDiagnostic[]`, que fará os
  códigos das famílias chegarem à execução real, é implementação de backlog.
- O replay dourado, na primeira execução, encontrou divergência real: a regra de
  Sturges era calculada com o coeficiente decimal 3,322, que aproxima log₂(10)
  por baixo e, em toda potência de dois, empurrava um resultado inteiro para o
  inteiro seguinte (n = 8 rendia 5 classes onde a regra pede 4). O motor passou a
  calcular com `log₂` direto, como o próprio comentário já declarava. É o
  primeiro achado do instrumento que esta ADR institui.
- Essa correção muda saída numérica, então o motor vai a `2.1.0` nos dois
  runtimes: comportamento numérico diferente sob a mesma versão gravada tornaria
  irreprodutível justamente o que este contrato promete. Nenhum perfil normativo
  ou artefato de release fixa a versão do motor, então a liberação da
  [#52](https://github.com/ale-arc/aimob-privado/issues/52) segue válida.
- A semente sai do motor, do comando, do compilador e dos caminhos que só a
  encaminhavam. Ela permanece, como registro histórico e sem migração, na coluna
  `model_runs.seed`, no `modelConfiguration` do rascunho e na superfície web que
  os edita — resíduo conhecido de um campo agora sem consumidor, cuja retirada é
  mudança de superfície de produto, não deste contrato.
