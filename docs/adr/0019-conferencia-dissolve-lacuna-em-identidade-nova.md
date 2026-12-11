# ADR 0019: a conferência dissolve a lacuna em identidade nova, e os extremos declarados são inclusivos por decisão do contrato

- Status: Accepted
- Data: 2026-08-15
- Escopo: perfis normativos (`normative/profiles/`), carregadores TypeScript e Python, crivo de limite por fator do motor

## Contexto

O perfil `NBR14653-2@2011.v2` publicou `rules.factorTreatment.factorLimits` com a lacuna declarada: `perFactor: null` e `perFactorPendingConference: true`, porque o intervalo de ajuste por fator do Anexo B só tinha respaldo de fonte secundária. A conferência no texto integral ([#240](https://github.com/ale-arc/aimob-privado/issues/240)) apurou os fatos que faltavam:

- o item exato é **B.2.2**, subitem de B.2 dentro de anexo normativo, e o intervalo é **0,50 a 2,00** por fator isolado;
- é **critério definitório**, não obrigação nem recomendação — quem recomenda é o item pai B.2/B.2.1;
- a norma **não prescreve consequência**: não manda excluir o dado que fique fora;
- a base de cálculo é o avaliando **ou** o paradigma, alternativamente;
- a norma **não diz se os extremos entram** no intervalo, nem aqui nem na Tabela 3.

Dissolver a lacuna muda o conteúdo do perfil, e conteúdo mudado muda o `profileHash`. Duas perguntas ficaram abertas, e este ADR responde às duas.

### Primeira: qual identidade carrega o número conferido

Três formas foram consideradas:

1. **Preencher a `2011.v2` no lugar.** O README de `normative/profiles` diz que "conferir os números é o que dissolve a lacuna", o que sugere preenchimento; e o `CONTEXT.md` §"Linhagem normativa" enumera o que **cria** identidade nova — edição corrigida, errata, emenda, nova edição — e conferir o texto da própria edição 2011 não é nenhum desses eventos. Mas o `profileHash` embutido é o selo com que toda execução por fatores foi gravada: `model_runs.profile_hash` e `method_execution_commands.normative_hash` são `NOT NULL` desde as migrações 015 e 054, e `resolveNormativeProfileBySeal` é o único caminho de reprodução a partir do selo. Trocar o hash de uma identidade publicada torna **permanentemente irreproduzível** toda execução selada contra o hash antigo, e a recusa é fail-closed (`ExecutionReproductionRefusal`). Nenhum teste do repositório objetaria: a suíte recalcula hashes em tempo de execução e os goldens são da `2011.v1`. O dano seria invisível no CI e visível só no acervo persistido — exatamente o que o ADR 0001 escreveu para impedir: "Reescrever o perfil usado em uma execução destruiria a explicação do resultado e permitiria uma migração silenciosa de claims."
2. **Mintar a `2011.v4` superando a `2011.v2`.** A supersessão marcaria a v2 como `superseded`, e perfil superado "não fundamenta claim vigente". Isso migraria os consumidores por decisão alheia, e a linhagem de supersessão responde a evento da norma — que não houve.
3. **Mintar a `2011.v4` como identidade paralela ativa, sem supersessão.** É a forma que o commit `c3938a2` já adotou ao criar a `2011.v2` a partir da `2011.v1`: duas identidades ativas da mesma edição 2011, nenhuma superando a outra, cada vertical declarando explicitamente qual usa.

### Segunda: os extremos entram no intervalo

O motor já compara `lower <= valor <= upper` — nos intervalos da Tabela 3 (`aimob_analytics/normative.py`) e no crivo por fator. A norma silencia. Manter a convenção é escolha do produto, e escrevê-la no perfil sem qualificação a faria passar por leitura da norma, que é o defeito que a ADR 0008 nomeia.

## Decisão

**1. Conferência que dissolve lacuna cria identidade nova, sem supersessão.** Adotamos a forma 3. A `2011.v4` nasce com o conteúdo íntegro da identidade publicada anterior mais o limite por fator conferido e a referência descida ao item B.2.2. As anteriores permanecem byte a byte como estão — mesmo arquivo, mesmo hash, mesma entrada de manifesto, ciclo de vida `active` — e continuam fundamentando as execuções que fundamentaram. Nenhum consumidor migra sozinho: quem quiser o número conferido declara a `2011.v4`.

**1b. A identidade que a conferência ia usar nasceu antes, por outra frente.** Esta decisão foi escrita para a `2011.v3`, e a `2011.v3` foi publicada no intervalo pela [#137](https://github.com/ale-arc/aimob-privado/issues/137), com a nota da Tabela 5. Na integração, o número conferido seguiu para a `2011.v4` — superconjunto exato da `2011.v3` —, e não reescreveu o que já estava publicado. É a própria regra desta ADR aplicada a ela mesma: o que decide não é quem escreveu primeiro, é quem publicou primeiro.

As duas adições eram disjuntas (`rules.precision.unclassified` de um lado, `factorTreatment.factorLimits` do outro), e por isso a integração foi soma e não escolha. Não é garantia: duas frentes que tocassem o mesmo bloco não teriam essa saída. O que faltou foi reserva — o README passa a registrar a próxima identidade livre, e reservá-la ali é o passo que impede a colisão em vez de remediá-la.

Perfil publicado é imutável porque é selo, não porque a norma mudou. O `CONTEXT.md` enumera os eventos da norma que **obrigam** identidade nova; ele não é a lista exaustiva do que a **permite**. A imutabilidade do documento selado é a razão independente, e ela vale para qualquer mudança de conteúdo de um perfil publicado — conferência incluída.

**2. O limite conferido não viaja sozinho.** Quando `perFactor` traz valor, o bloco passa a exigir, nos dois runtimes:

| Campo | Fato que codifica |
| --- | --- |
| `referenceId` | o item exato do anexo (`NBR2-B.2.2`) |
| `recommendationReferenceId` | o item pai onde mora a recomendação (`NBR2-B.2`) |
| `nature` | `definitional`, `requirement` ou `recommendation` |
| `consequencePrescribed` | fixo em `false`: a norma não manda excluir |
| `admittedBases` | `appraised_property` e/ou `paradigm_situation` |
| `boundsInclusive` | fixo em `true`: a convenção que o motor implementa |
| `boundsInclusivePrescribed` | fixo em `false`: a norma não a prescreve |

Quando `perFactor` é `null`, nenhum desses campos pode existir — lacuna não qualifica número que não carrega. O par valor × pendência continua travado nos dois sentidos.

**2b. O `changeKind` da v4 diz `edition` por eliminação, e não porque houve evento da norma.** O enum de `changeKind` (`packages/contracts/src/normative-governance.ts`, e o mesmo em `governance.schema.json`) admite `edition`, `corrected_edition`, `erratum`, `amendment` e `custom`; perfil oficial não pode usar `custom`, e os outros três afirmam evento da norma que aqui não houve — a edição 2011 não foi corrigida, emendada nem errata. Sobra `edition`, que a `2011.v1` e a `2011.v2` já usam pela mesma falta de termo: a v2 nasceu de ampliação de cobertura, que também não é evento da norma.

A divergência fica **explicitada, e não substituída em silêncio**: o vocabulário de governança não tem termo para conferência que dissolve lacuna, e o valor gravado na v4 não deve ser lido como afirmação de que a ABNT publicou algo. Corrigir o vocabulário mexe num enum de contrato versionado e nas duas validações que o leem, alcança as quatro identidades já gravadas, e é decisão maior do que esta issue — fica como ticket próprio (#387), resolvido posteriormente pela ADR 0031.

**3. Os extremos entram, por decisão do contrato.** O registro fica no próprio perfil, no par `boundsInclusive` / `boundsInclusivePrescribed`, e não só neste ADR. O perfil é onde o produto já declara o que a norma não prescreve (`compositionFormPrescribed`, `offerFactor.valuePrescribed`, `sanitation.criterionPrescribed`); pôr a convenção em prosa e o comportamento em código deixaria os dois livres para divergir sem que nada reprovasse. Declarada no perfil e travada no carregamento, a convenção não pode ser afirmada ao contrário do que o motor faz.

## Consequências

- A edição 2011 passa a ter quatro identidades ativas: `2011.v1` (tratamento científico), `2011.v2` (fatores com a lacuna declarada), `2011.v3` (a nota da Tabela 5, ainda com a lacuna) e `2011.v4` (fatores com o limite conferido). O README de `normative/profiles` registra qual delas carrega o quê e qual é a próxima identidade livre.
- Execuções seladas contra o hash da `2011.v2` continuam reproduzíveis; a `2011.v2` não deixa de existir e não vira registro histórico.
- O crivo por fator isolado, que `_factor_limits_diagnostic` já implementava atrás da lacuna, passa a valer para quem declarar a `2011.v4` — sem uma linha nova de motor. O veredito leva no detalhe a natureza definitória, a ausência de consequência e as bases admitidas, para que `blocked` não seja lido como exclusão ordenada pela norma.
- Uma issue que precise mintar a identidade seguinte parte da `2011.v4` e reserva a `2011.v5` no README antes de escolher o número; duas issues paralelas não podem mintar a mesma — e já tentaram.
- Preencher uma lacuna declarada num perfil publicado passa a ser, sempre, minta de identidade. Um `perFactorPendingConference: true` que sobrevive numa identidade antiga afirma o que aquele documento carrega, não o estado do mundo: a data e a fonte da conferência são proveniência de governança, e vivem no `governance-manifest.json` da identidade que traz o número.
