# ADR 0004: evidência de homologabilidade por método e cenário

- Status: Accepted
- Data: 2026-08-01
- Escopo: AIMOB Urbano, assurance de método por perfil e cenário

## Contexto

O protocolo de homologação independente do AIMOB Urbano já determinou que uma declaração depende de validação computacional, profissional e institucional, de um pacote imutável de evidências e de autorização limitada ao escopo. A [ADR 0001](0001-normative-claim-taxonomy-and-profile-governance.md) separou conteúdo derivado, enquadramento candidato, validação profissional, aprovação institucional e claim de conformidade. Decisões anteriores já tornavam falha, ausência e `skipped` obrigatório condições de `not_approved` e limitavam a paridade com programas de referência a resultados e jornadas verificáveis.

Ainda faltava uma regra operacional para responder quando a evidência de um método está completa. Sem essa regra, “método homologado” poderia significar apenas que existe código, que uma amostra produziu resultado, que um profissional revisou um laudo ou que a organização publicou um release. Também seria possível extrapolar uma validação de uma tipologia, cenário, versão ou ambiente para outro sem evidência.

A decisão da issue [Definir a evidência que encerra a homologação de cada método](https://github.com/ale-arc/aimob-privado/issues/9) foi tomada em sessão humana síncrona. Ela define a unidade, o contrato, a matriz de evidências, os bloqueadores, os papéis e a separação entre homologabilidade, aprovação, release e claim. Não declara que qualquer método atual já satisfaça esses requisitos.

## Decisão

### 1. Unidade canônica e significado de homologável

A unidade canônica é o **perfil de assurance**, chamado `AssuranceProfile` no vocabulário técnico. Ele é uma combinação fechada e versionada de:

```text
versão do produto + versão do motor + identidade do perfil normativo
+ método + tipologia + cenário
+ contrato de entrada + contrato de saída + contrato do método
+ ambiente + política de tolerância + pacote de evidências
```

O `AssuranceProfile` não é o perfil normativo da ADR 0001. O perfil normativo identifica a base de regras e sua linhagem; o perfil de assurance aplica essa base, um método e um pacote de evidências a um escopo executável. O método genérico não recebe o rótulo “homologado”. Uma matriz pode mostrar vários perfis do mesmo método, mas a conclusão pertence a cada célula método × tipologia × cenário × versão × ambiente.

**Homologável** é uma condição derivada, não um estado editável. Um perfil é homologável somente quando possui contrato de método válido, todas as evidências obrigatórias das quatro classes mínimas estão satisfeitas, todo requisito condicional está formalmente resolvido e não existe bloqueador. A condição não é herdada nem extrapolada para outro perfil.

Homologabilidade não significa automaticamente:

- aprovação institucional;
- release operacional;
- claim de conformidade;
- certificação da ABNT;
- paridade com um programa de referência fora do escopo diferencial comprovado.

### 2. Contrato de assurance do método

Cada perfil referencia um `MethodAssuranceContract` versionado e identificado por hash. O contrato converte as exigências genéricas em critérios verificáveis para aquele método. Ele deve declarar, no mínimo:

- contratos de entrada e saída, unidades, transformações e regras de arredondamento;
- pré-condições, qualidade mínima dos dados e domínio de validade;
- diagnósticos estatísticos, normativos e operacionais obrigatórios;
- tratamento explícito de falha, erro, omissão e `skipped`;
- matriz de casos dourados, incluindo fluxo normal, limites, ausência e entradas inválidas;
- oráculo independente ou invariantes verificáveis;
- tolerâncias numéricas, de arredondamento e de decisão definidas antes da execução;
- requisitos normativos aplicáveis e critérios de `not_applicable`;
- papéis profissionais, artefatos, conteúdo mínimo do relatório, pressupostos e limitações;
- tipologias, cenários e usos permitidos, além de extrapolações proibidas.

Uma comparação diferencial com um programa de referência é obrigatória apenas quando o perfil pretende sustentar paridade com essa referência. A existência do método nesse programa ou no AIMOB não substitui contrato, oráculo, tolerância ou resultado reproduzível.

Sem `MethodAssuranceContract` válido, a célula permanece bloqueada. Tolerância escolhida ou alterada depois de observados os resultados invalida a execução como evidência de aprovação.

### 3. Manifesto e matriz de evidências

Cada `AssuranceProfile` possui um manifesto imutável e versionado. O manifesto liga identidades e hashes; ele não depende de “última versão”, nome de arquivo ou posição em uma coleção. A representação persistida será definida na implementação, mas deve preservar semanticamente:

```text
schemaVersion
assuranceProfileId, assuranceProfileVersion, assuranceProfileHash
normativeProfileId, normativeProfileVersion, normativeProfileHash
methodContractId, methodContractVersion, methodContractHash
scope: productVersion, engineVersion, method, typology, scenario,
       inputContract, outputContract, environment, tolerancePolicy
evidencePackageId, evidencePackageHash
evidenceItems: requirementId, class, applicability, status, references,
               owner, reviewer, recordedAt, rationale
executions: inputs, outputs, rawResults, diagnostics, logs, versions, hashes
professionalReviews: identities, qualifications, independence, opinions, hashes
operationalEvidence: controls, tests, artifacts, decisions, hashes
governanceDecisions: approval, release, claim, suspension, withdrawal
```

Um PDF, parecer, execução ou declaração isolada não satisfaz uma classe inteira. Cada requisito possui vínculo explícito com a evidência correspondente, o responsável por produzi-la, o revisor e a decisão. Entradas, saídas, resultados brutos, relatórios, pareceres, assinaturas, ART/RRT quando aplicável, ambiente, versões e hashes são preservados.

### 4. Classes mínimas de evidência

#### 4.1 Computacional e estatística

O núcleo obrigatório comum a todos os métodos contém:

- casos dourados determinísticos para fluxo normal, limites, ausência e entrada inválida;
- oráculo independente ou invariantes capazes de detectar resultado incorreto;
- execução reproduzível com versões, ambiente, entradas e saídas identificados por hash;
- tolerâncias pré-registradas e critérios objetivos de aprovação;
- resultados brutos, diagnósticos, logs e hashes dos artefatos;
- testes estatísticos e invariantes específicos do `MethodAssuranceContract`;
- comparação diferencial quando houver claim de paridade com uma referência externa.

O oráculo não pode ser apenas outra chamada ao mesmo caminho de implementação sob teste. Quando não existir valor de referência único, o contrato deve declarar invariantes, propriedades, intervalos ou comparação independente suficiente para a decisão.

#### 4.2 Normativa e documental

O perfil contém uma matriz que liga cada requisito aplicável à sua fonte, interpretação operacional e evidência. Edição, versão corrigida, errata, data de conferência e identidade do perfil normativo fazem parte da proveniência. O pacote registra pressupostos, limitações, condições de uso, artefatos exigidos e conformidade PDF/A quando aplicável.

Ausência de acesso autorizado ao texto normativo necessário, divergência não resolvida entre fonte e contrato, requisito sem evidência ou linguagem pública mais ampla que o escopo são bloqueadores. Conteúdo derivado da norma continua sem redistribuir indevidamente seu texto integral.

#### 4.3 Profissional

O perfil exige revisão independente por profissional qualificado para o método e o escopo. A evidência registra identidade, qualificação, registro e jurisdição, escopo da revisão, independência, parecer, ressalvas, data e versão/hashes revisados. Assinatura profissional e ART/RRT são vinculadas e verificadas quando a política do serviço as resolver como aplicáveis; um checkbox ou campo preenchido sem evidência não satisfaz o requisito.

A revisão profissional não é inferida da conclusão de uma avaliação individual. Ela deve ser registrada explicitamente como evidência da promessa `professional_validation` para o `AssuranceProfile` correspondente.

#### 4.4 Institucional mínima

Para ser homologável no ambiente declarado, o perfil comprova:

- identidade e autorização dos atores;
- isolamento de organização/tenant e RLS quando aplicável;
- proveniência e trilha de auditoria;
- integridade e reprodutibilidade dos artefatos;
- geração e validação documental, inclusive PDF/A quando requerido;
- backup e restauração do pacote de evidências.

Controles de serviço completos pertencem ao gate de release operacional. SLA/SLO, RPO/RTO, retenção, monitoramento, alertas, suporte, rollback e resposta a incidentes precisam estar comprovados antes do release, mas sua ausência não transforma um cálculo correto em incorreto. Ela mantém o perfil sem autorização operacional e proíbe linguagem de prontidão para produção.

### 5. Estados, aplicabilidade e regra de fechamento

As dimensões permanecem separadas:

| Dimensão | Estados ou decisões | Significado |
| --- | --- | --- |
| Promessa/evidência | `pending`, `satisfied`, `rejected`, `withdrawn` | Estado da decisão e de sua evidência, compatível com a ADR 0001. |
| Aplicabilidade | `required`, `conditional`, `not_applicable` | `not_applicable` é uma decisão revisada, nunca ausência ou `skipped`. |
| Perfil de assurance | `draft`, `active`, `superseded`, `withdrawn` | Ciclo de vida do perfil; `active` não prova homologabilidade. |
| Resultado de fechamento | `homologable` ou `not_approved` | Resultado derivado da matriz, não editável manualmente. |
| Governança | aprovação, release e claim | Autorizações independentes, registradas e ordenadas. |

Um requisito `conditional` só pode ser resolvido como `not_applicable` quando houver justificativa, base normativa, responsável, revisor e data. Ele é considerado resolvido para o fechamento, mas não é falsamente marcado como `satisfied`.

O resultado é `not_approved` quando existir qualquer uma destas condições:

- contrato do método ausente, inválido, divergente ou sem hash;
- requisito obrigatório `pending`, `rejected` ou `withdrawn`;
- falha, erro, omissão ou `skipped` de checagem obrigatória;
- `not_applicable` sem justificativa, base ou revisão;
- tolerância definida retrospectivamente;
- caso dourado, oráculo/invariante ou execução reproduzível insuficiente;
- divergência de versão, ambiente, tenant, escopo, identidade ou hash;
- revisor sem qualificação ou independência exigida;
- assinatura, ART/RRT ou controle institucional mínimo ausente quando aplicável;
- perfil normativo ou de assurance superado, retirado ou materialmente alterado;
- achado ou alerta material sem justificativa e aceite do responsável profissional.

Um alerta pode ser não bloqueador somente quando o contrato permitir essa classificação e o impacto, a justificativa e o aceite profissional estiverem registrados. A regra é conjuntiva: todas as células obrigatórias precisam estar `satisfied`, e todas as condicionais precisam estar satisfeitas ou formalmente `not_applicable`.

### 6. Responsabilidades e independência

O pacote separa, no mínimo, quatro responsabilidades:

1. autor ou executor do método;
2. validador computacional independente;
3. revisor profissional qualificado para o escopo;
4. aprovador institucional do pacote e do release.

A mesma pessoa não pode executar e validar independentemente o próprio resultado nem ser a única aprovadora de toda a cadeia. A revisão profissional respeita também a independência definida na [ADR 0003](0003-professional-appraisal-aggregate.md): o revisor não é o autor nem o responsável técnico da unidade revisada. Métodos de maior risco, novidade ou amplitude podem exigir especialista adicional ou entidade externa conforme o contrato e a política institucional; nenhum número adicional é presumido sem essa regra explícita.

### 7. Aprovação, release e claim

Homologabilidade é pré-condição, mas não substitui as autorizações subsequentes:

1. **Aprovação institucional:** aceita o pacote de evidências para o perfil exato.
2. **Release operacional:** autoriza a versão aprovada no ambiente e no escopo declarados, após comprovação dos controles de serviço.
3. **Claim de conformidade:** autoriza linguagem pública específica depois de aprovação e release, com perfil atual e pacote vigente.

Esta ADR refina a descrição da aprovação institucional na ADR 0001: aceitar um pacote e autorizar seu release são decisões relacionadas, mas separadas. A implementação atual ainda não possui um estágio próprio de release e não deve inferi-lo de `institutionalApproval.status === 'satisfied'`.

Um claim registra versão, data, escopo, limitações, responsável e ponteiro verificável para o pacote de evidências. Ele nunca se aplica globalmente ao “AIMOB”, a todos os cenários de um método ou a métodos ainda não validados. Perfil normativo personalizado continua sem autorizar claim oficial. Mudança material, supersessão ou retirada suspende o release e o claim afetados até análise de impacto e revalidação.

### 8. Preservação, mudanças e linhagem

O dossiê é append-only. Evidência aprovada nunca é sobrescrita; correção produz nova referência e nova versão do manifesto. Decisões de aprovação, release, claim, suspensão e retirada possuem ator, instante, razão, escopo e hashes próprios. O histórico permanece consultável após `superseded` ou `withdrawn` e só pode ser apresentado como histórico.

É mudança material qualquer alteração capaz de afetar o resultado, sua interpretação, sua reprodução ou a decisão de uso, incluindo versão do produto ou motor, método, perfil normativo, contrato, tipologia, cenário, entrada/saída, transformação, ambiente, tolerância, caso dourado, oráculo, diagnóstico, artefato obrigatório ou controle institucional. A mudança suspende o perfil afetado, exige análise de impacto e cria nova versão quando houver alteração do escopo ou da evidência aprovada.

A política institucional de retenção e a prova de restauração são obrigatórias antes do release. A duração concreta, os RPO/RTO e os responsáveis operacionais serão definidos no perfil institucional correspondente; ausência dessa definição não é convertida em valor padrão otimista.

### 9. Casos concretos

| Cenário | Resultado canônico |
| --- | --- |
| O método passa para apartamentos, mas não foi validado para terrenos | Somente o perfil de apartamentos pode ser homologável; não há herança entre tipologias. |
| Um diagnóstico obrigatório foi executado como `skipped` | O fechamento resulta em `not_approved`, ainda que o valor calculado pareça plausível. |
| Um requisito condicional foi omitido por não parecer relevante | Continua bloqueado até decisão `not_applicable` justificada e revisada. |
| Evidências computacionais e profissionais estão completas, mas SLA/RPO/RTO não | O perfil pode ser homologável, mas não pode receber release operacional nem linguagem de prontidão para produção. |
| Não há comparação com o programa de referência | Bloqueia somente um perfil que pretenda claim de paridade com esse programa; não invalida um oráculo independente adequado a outro escopo. |
| Uma atualização do motor altera arredondamento ou diagnóstico | Suspende o perfil atingido e exige nova versão, análise de impacto e revalidação. |
| O mesmo profissional implementa e valida o método | A independência não foi satisfeita e o perfil permanece `not_approved`. |
| Um perfil aprovado é retirado | Evidências permanecem históricas, mas release e claim vigentes são suspensos. |

### 10. Compatibilidade e limites de implementação

O contrato atual `NormativeAssurance` já possui identidade do perfil normativo, escopo fechado, pacote de evidências e promessas com estados `pending`, `satisfied`, `rejected` e `withdrawn`. Ele é uma base compatível, mas ainda não representa integralmente esta decisão:

- não possui a entidade/versionamento explícito de `AssuranceProfile`;
- não referencia `MethodAssuranceContract` nem matriz de requisitos;
- não modela aplicabilidade revisada de cada evidência;
- não deriva `homologable`/`not_approved` pela regra conjuntiva;
- não separa release operacional de aprovação institucional;
- não registra os quatro papéis e todos os controles documentais/operacionais aqui exigidos.

Os estados atuais `professionally_validated`, `institutionally_approved` e `conformity_claimed` não devem ser reinterpretados como prova automática de homologabilidade enquanto essas lacunas existirem. O `ProfessionalAppraisal` da ADR 0003 pode vincular evidências ao perfil de assurance, mas a conclusão de uma avaliação individual não homologa o método por inferência.

Esta ADR é uma decisão de wayfinding. Ela não altera contratos, banco, APIs, motores, relatórios ou claims existentes. A arquitetura, os módulos profundos, os seams e a estratégia de migração serão definidos pelas decisões seguintes do mapa; a implementação deverá preservar compatibilidade histórica sem inventar aprovação para registros incompletos.

## Consequências

### Benefícios

- A homologação deixa de ser um rótulo amplo e passa a ser uma conclusão reproduzível por perfil e cenário.
- Evidência estatística, normativa, documental, profissional e operacional pode ser auditada pela mesma chave de escopo.
- Falha fechada, independência e tolerância prévia reduzem aprovações retrospectivas ou autorreferentes.
- Aprovação, release e claim passam a ter responsabilidades e efeitos distintos.
- Mudanças materiais preservam o histórico e suspendem apenas os perfis realmente afetados.

### Custos e trabalho posterior

- Cada método precisará de contrato, casos dourados, oráculo/invariantes, tolerâncias e matriz normativa próprios.
- Os contratos atuais de governança precisarão ganhar perfil de assurance, matriz de evidências, release e segregação de papéis.
- A integração concreta de identidade, assinatura, registro profissional e ART/RRT ainda precisa de provedores e regras institucionais verificáveis.
- SLA/SLO, RPO/RTO, retenção, backup, observabilidade, suporte e resposta a incidentes precisarão ser quantificados para cada ambiente de release.
- Migrações futuras devem preservar registros atuais como históricos e nunca convertê-los automaticamente em perfis homologáveis.

## Evidências e limites

- A decisão humana foi confirmada item a item e em síntese na sessão de wayfinding da issue [Definir a evidência que encerra a homologação de cada método](https://github.com/ale-arc/aimob-privado/issues/9).
- `packages/contracts/src/normative-governance.ts` preserva hoje o perfil normativo, o escopo, as promessas e sua ordem, mas não contém o contrato por método, a matriz de evidências ou o release separado.
- A [ADR 0001](0001-normative-claim-taxonomy-and-profile-governance.md) fornece a taxonomia de promessas e a governança da linhagem normativa.
- A [ADR 0003](0003-professional-appraisal-aggregate.md) separa conclusão profissional, assinatura, revisão e aprovação institucional por avaliando.

Essas fontes sustentam a decisão de domínio. Elas não provam que um método, perfil, release ou claim atual do AIMOB já tenha sido homologado, aprovado ou validado de forma independente.
