# ADR 0039: ordem das ondas de migração e retirada dos runtimes server-side

- Status: Accepted; estratégia de migração incremental e topologia de executáveis substituídas pela [ADR 0040](0040-reconstrucao-rust-supabase.md); executáveis de servidor e PostgreSQL suspensos pela [ADR 0042](0042-arquitetura-offline-tauri-sqlite.md)
- Data: 2026-08-30
- Escopo: decomposição incremental da migração do AIMOB para React/TypeScript no frontend, Rust no servidor e PostgreSQL/PostGIS como sistema de registro

## Contexto

A [ADR 0032](0032-rust-como-runtime-alvo-do-backend-e-do-motor.md) definiu Rust como o único runtime server-side do estado-alvo. A [ADR 0033](0033-protocolo-de-equivalencia-e-promocao-do-motor-rust.md) definiu a qualificação do motor; a [ADR 0034](0034-topologia-de-execucao-e-isolamento-dos-executaveis-rust.md) separou API, worker e migrador; a [ADR 0035](0035-preservacao-historica-e-compatibilidade-na-migracao-rust.md) preservou fatos, contratos e resultados históricos; a [ADR 0036](0036-fronteira-documental-rust-e-adapters-externos.md) definiu a fronteira documental; a [ADR 0037](0037-gates-locais-e-prontidao-da-migracao-rust.md) definiu gates locais e evidência; e a [ADR 0038](0038-ciclo-de-vida-de-autoridade-shadow-rollback-e-retirada.md) definiu shadow, cutover, rollback e retirada.

Faltava ordenar essas decisões numa rota implementável que reduzisse o risco sem criar um segundo produto, um big bang ou dois donos produtivos da mesma capacidade. A ordem precisa manter o AIMOB implantável em cada incremento, preservar a jornada LP-01 a LP-09 do método comparativo linear, distinguir compatibilidade, validação profissional, homologabilidade e aprovação institucional e declarar quando Python, NestJS e as dependências server-side do Bun e do Node podem realmente sair.

A decisão foi confirmada em sessão HITL de wayfinding em [Definir a ordem das ondas de migração e a retirada de NestJS e Python](https://github.com/ale-arc/aimob-privado/issues/433). Esta ADR ordena o trabalho e os atos de autoridade. Ela não implementa a migração, não ativa runtime, não executa corte, não valida profissionalmente o método e não declara paridade ou conformidade normativa.

## Decisão

### 1. O estado-alvo continua simples e explícito

O frontend, os contratos consumidos pela interface, os testes web e sua toolchain permanecem em React e TypeScript. Toda implementação server-side nova pertence ao workspace Rust e aos executáveis `aimob-api`, `aimob-worker`, `aimob-migrate` e `aimob-lifecycle`, de acordo com a responsabilidade de cada processo. PostgreSQL/PostGIS permanece como sistema de registro, com RLS, auditoria, fila e outbox duráveis.

NestJS, Python e o papel server-side de Bun/Node são predecessores transitórios. Eles não recebem novas abstrações de longo prazo, não se tornam fallback automático do Rust e não conservam autoridade apenas porque o código ainda existe. Gotenberg, LibreOffice e veraPDF podem permanecer como infraestrutura externa atrás de adapters Rust.

Redes neurais, DEA, regressão não linear, regressão espacial e demais ondas O2 a O5 continuam fora deste esforço. O tratamento por fatores existente é migrado somente como compatibilidade observável; sua presença em Rust não cria claim de paridade O2, homologabilidade, aprovação institucional ou atendimento normativo completo.

### 2. A unidade de migração é o `CutoverGroup`, não o controller nem o arquivo

A decomposição segue os módulos profundos e ownerships da [ADR 0005](0005-target-architecture-deep-modules-and-seams.md). Controllers, tabelas ou itens LP isolados não são fronteiras de autoridade por si mesmos.

Cada onda declara um ou mais `AuthorityScope`s estáveis. Escopos que não podem mudar independentemente formam um `CutoverGroup` e mudam autoridade num único compare-and-swap. Uma separação entre leitura e escrita só é permitida quando contrato, cache, projeções, RLS, efeitos e compatibilidade histórica comprovam independência; se essa prova falhar, os escopos retornam ao mesmo grupo atômico.

Para cada `CutoverGroup`, o backlog conserva a seguinte cadeia de entregáveis, sem fundir poderes distintos:

1. contrato, inventário de obrigações e `WaveGateManifest`;
2. implementação de domínio e aplicação Rust;
3. adapters e integração com PostgreSQL, HTTP, fila ou documentos;
4. contratos neutros, qualificação e shadow;
5. cutover operacional e readback da autoridade;
6. observação, reverse shadow quando aplicável, retirada do escopo e receipt;
7. limpeza de código, testes ou schema, sempre depois da retirada aplicável.

No tracker, contrato/manifest, implementação e adapters compõem o ticket técnico `C` da onda, mas permanecem checkpoints e commits distintos dentro dele. Qualificação/shadow (`Q`), cutover (`X`), observação/retirement (`R`) e limpeza (`P`) são tickets separados. Essa compactação preserva uma fronteira de construção coesa sem permitir que merge, evidência, autoridade, retirada ou exclusão sejam tratados como o mesmo ato. W5 possui apenas `C` e `Q`, pois o substrato protegido não recebe uma ativação autônoma: seu primeiro uso autoritativo ocorre com W6.

Merge ou implantação das etapas de construção não autorizam cutover. `CutoverReceipt` não autoriza retirada. `RetirementReceipt` de escopo não autoriza apagar história, migrations, cápsulas ou evidência sob custódia.

### 3. Gates comuns governam todas as ondas

Antes do cutover de qualquer grupo, o gate de entrada exige, no alcance aplicável:

- expansão aditiva aplicada pelo `aimob-migrate` e reconciliada;
- backfill completo, com contagens, hashes e divergências registrados;
- contrato neutro e OpenAPI corrente, sem operação ou payload órfão;
- build candidato, configuração, principals, capabilities e digests registrados;
- `WaveGateManifest`, parâmetros medidos e envelope de rollback congelados;
- admissão, plano e ledger de shadow íntegros;
- qualificação e adjudicação exigidas para o escopo;
- predecessor corrente, observável e `rollback_eligible`;
- migrations, manifests, statements e parâmetros assinados e verificáveis.

O ato de corte exige freeze, drain, classificação explícita dos trabalhos em voo, compatibilidade exata para qualquer transferência de job enfileirado, compare-and-swap atômico, readback, smoke e `CutoverReceipt`. Job não é reserializado, rebound ou atribuído ao sucessor silenciosamente. Trabalho `legacy-only` é drenado ou cancelado por decisão explícita e auditável.

O próximo cutover independente pode começar quando o anterior alcançar `post_activation_verified`, o evidence plane permanecer íntegro e não existir suspensão ou bloqueador aberto. A janela de observação do grupo anterior pode continuar em paralelo. Nunca há dois atos de cutover ativos ao mesmo tempo.

A onda de produto só encerra seu lifecycle quando todos os seus grupos aplicáveis alcançam `ScopeRetired`. Sua ativação é um marco intermediário, não conclusão. Retirada exige a janela composta pré-registrada, volume e estratos suficientes, reverse shadow ou rehearsal corrente quando aplicável, ausência de divergência, incidente ou trabalho `legacy-only`, custódia selada e `RetirementReceipt`. W0 é a exceção de infraestrutura: `migrations.apply` precisa permanecer autoritativo durante as ondas seguintes; W0-R aposenta o predecessor shell sem aposentar esse scope.

Duração, volume, lag, deadlines, RTO, budgets e thresholds não recebem defaults globais inventados nesta ADR. Cada `WaveGateManifest` mede e congela os valores antes do holdout; ausência ou mudança material bloqueia ou reinicia o alcance afetado.

### 4. W0 estabelece a fundação e corta somente a autoridade de migrations antes da primeira autoridade de domínio Rust

W0 não corta uma vertical de produto. Seu único `AuthorityScope` autoritativo é `migrations.apply`, agrupado sozinho em `CG-MIGRATIONS`; os demais componentes de W0 criam as condições reutilizadas pelas ondas seguintes:

- inventário versionado e completo de `AuthorityScope`, `CutoverGroup`, rotas, operações, job types, readers, writers, timers, comandos, cápsulas e runtimes, incluindo a alternativa condicional W7/W8; o alcance exato é selado no `WaveGateManifest` antes da admissão de cada onda;
- schemas versionados de manifests, statements, decisions, receipts e evidência;
- registry de scopes, epochs, instances, principals, capabilities e lineage no PostgreSQL;
- effect gates para HTTP, enqueue, claim, heartbeat, completion, outbox e migrador;
- controlador externo `aimob-lifecycle`, que reconcilia o router e os effect gates fail-closed, sem servir tráfego tenant-scoped nem usar o NestJS como proxy;
- contratos neutros, JSON Schemas 2020-12, OpenAPI 3.1, vetores cross-runtime, corpus histórico e harness black-box dual-target;
- runner local, CAS de evidências, inventário de runtime/SBOM e rehearsals da ADR 0037;
- workspace, toolchains e executáveis Rust reproduzíveis;
- consumidor Rust de `NormativePolicy` com `qualification_evidence_complete` e o veredito nomeado exigido pelo owner, como fundamento anterior à API linear;
- `aimob-migrate` com `qualification_evidence_complete` e o veredito de migration aplicável; `migrations.apply` e `CG-MIGRATIONS` são registrados antes de sua ativação.

O migrador legado pode aplicar uma última expansão aditiva cujo pacote técnico e veredito aplicável estejam correntes, para instalar o sucessor. Depois disso ele fica offline como predecessor recuperável e não concorre com `aimob-migrate`. Nenhum startup de API ou worker executa migrations implicitamente.

A exclusividade do migrador é uma troca de autoridade, não simples implantação. W0-C constrói o sucessor; W0-Q produz a evidência e o veredito aplicáveis; W0-X executa `AuthorityActivation`, compare-and-swap, readback e um `CutoverReceipt` conclusivo; W0-R observa a janela, revoga startup, cron, CLI, principal produtivo e o envelope recuperável do migrador legado e emite `LegacyMigrationPredecessorRetired`. Esse receipt vincula a decisão, a prova operacional separada, a custódia da lineage e snapshots idênticos de `aimob-migrate` antes e depois; prova e receipt ficam persistidos no evidence plane na mesma transação que revoga o envelope. Ele não executa CAS terminal nem estabelece `ScopeRetired` para `migrations.apply`. Até esse receipt, o predecessor permanece somente offline e recuperável, sem dual-run.

W0 produz evidência técnica completa e os vereditos aplicáveis para schemas, hashes e o consumidor Rust de `NormativePolicy`, mas ainda não muda a autoridade de `resolve-and-snapshot`: enquanto NestJS produzir o comando canônico, ele continua congelando a política. Essa autoridade acompanha `CG-LINEAR-EXEC` em W9.

Os controles `linear-migration-shadow`, `executeRollback`, `legacy-contraction` e scripts antigos ficam congelados para leitura histórica ou substituídos por `aimob-lifecycle`. Semânticas enganosas não são portadas para Rust. O overlay Node/Bun permanece exclusivamente como recuperação do host NestJS remanescente, sem autoridade Rust e sem servir de fallback entre implementações, até sua revogação em W16.

### 5. A ordem total das ondas é W0 a W17

| Onda | `CutoverGroup` ou marco | Conteúdo e critério de saída |
| --- | --- | --- |
| W0 | `CG-MIGRATIONS` + fundação comum | Contratos, gates, lifecycle, registry, router, workspace Rust e consumidor de `NormativePolicy` atingem `qualification_evidence_complete` e os vereditos nomeados aplicáveis. `aimob-migrate` assume e conserva `migrations.apply` por `AuthorityActivation`, compare-and-swap, readback e `CutoverReceipt`; W0-R encerra somente o predecessor por `LegacyMigrationPredecessorRetired`. Nenhum domínio ou API é ativado. |
| W1 | `CG-WORKER-LINEAR` | `analytics.regression` e `analytics.model-search` mudam juntos. O grupo não admite autoridade mista entre regressão e busca. |
| W2 | `CG-WORKER-REPORT` | `report.generate` passa ao worker Rust. `Report` em Rust possui montagem, DOCX/PDF/A, adapters, `ReportProductionManifest`, hashes e o selamento técnico atômico da `ReportVersion` na transação terminal do job. Esse grupo não assina, revisa nem distribui o pacote documental publicado. |
| W3 | `CG-WORKER-FACTORS-COMPAT` | O job de fatores passa ao Rust apenas como compatibilidade do comportamento existente, sem claim O2. |
| RP | Retirada operacional do Python | Só depois dos receipts de W1 a W3 e da ausência de claim, lease, job, reverse shadow, rollback ou reader operacional dependente do processo Python. |
| W4 | `CG-HTTP-PUBLIC-VERIFY` | O endpoint público `GET /report-verifications/:code` muda isoladamente para Rust, com leitura histórica e resposta compatíveis. |
| W5 | Substrato HTTP protegido | OIDC, sessão, resolução de organização, consulta e veredito de membership pela interface publicada, RBAC, transação tenant-scoped e RLS são implementados em Rust e atingem `qualification_evidence_complete` mais os vereditos de identidade e segurança aplicáveis. A primeira ativação observável desse enforcement ocorre com W6; writes e ownership de membership permanecem em Provisioning/NestJS até W15. |
| W6 | `CG-MARKET-LIBRARY` | `MarketLibrary` recebe ports próprios, deixa o `DossierRepository` amplo e entrega observações/snapshots estáveis ao caso. |
| W7 | `CG-APPRAISAL-CASE-READ` | Leituras de caso, avaliando, vistoria, evidência, draft e auditoria passam ao Rust. Se a independência de leitura não for provada, W7 é incorporada atomicamente a W8. |
| W8 | `CG-APPRAISAL-CASE-WRITE` | Comandos, revisões, snapshots e `AuditedSample` passam ao Rust, preservando conflito, hash, auditoria, outbox e RLS na mesma transação. |
| W9 | `CG-LINEAR-EXEC` | `MethodExecution`, `NormativePolicy.resolve-and-snapshot`, estudos/comandos, enqueue, `model-runs`, `model-searches` e a facade temporária de jobs mudam juntos. |
| W10 | `CG-LINEAR-EVIDENCE` | Exploração, seleção profissional, diagnósticos, projeções, resultados de avaliação e decisões multi-base passam juntos como consumidores de W9. |
| W11 | `CG-PROFESSIONAL-IDENTITY` | Identidade profissional, verificações e sweeps mudam depois de existir outbox durável, idempotente e consumível por ambos os lados da fronteira. |
| W12 | `CG-CONCLUSION-DOC` | `ProfessionalAppraisal`, pipeline de conclusão, Report HTTP, exchange, assinatura, revisão, bundles e publicação do pacote documental mudam juntos. O grupo consome a `ReportVersion` exata já selada por W2 e não regenera nem sela novamente seus artefatos. O smoke termina na verificação pública de W4. |
| W13 | `CG-METHOD-ASSURANCE` | Perfis, pacotes, homologabilidade, aprovações institucionais, releases e claims passam ao Rust sem absorver controles do lifecycle. Ao fim, LP-01 a LP-09 podem formar uma candidata técnica O1. |
| W14 | `CG-FACTORS-API-COMPAT` | Somente depois de o pacote técnico O1 de W13 estar completo e corrente, a facade HTTP do tratamento por fatores muda como compatibilidade, sem ampliar equivalência funcional ou normativa. |
| W15 | `CG-PROVISIONING` | Organização, membros, settings, provisioning OIDC e bootstrap operacional migram; efeitos externos usam outbox, idempotência e compensação explícita. |
| W16 | Retirada NestJS/Node/Bun server-side | Depois dos receipts dos grupos autoritativos W4 e W6 a W15 — W5 é evidência consumida por W6 e não possui receipt próprio — nenhum controller, timer, observer, bootstrap, comando, rota, reader, writer, rollback ou principal produtivo depende desses runtimes. |
| W17 | Limpeza física e contrações | Código, imagens, packages, testes transitórios e schemas só são removidos depois dos receipts de runtime, fim do rollback e custódia aplicável. |

Os números expressam a ordem dos atos de autoridade. Construção, contratos e shadow de grupos independentes podem avançar antecipadamente quando não alterarem o build, o manifesto ou a configuração ativa de outra onda.

### 6. Os workers migram por job type e CutoverGroup, e o processo Python sai por último

O primeiro grupo autoritativo de produto é `CG-WORKER-LINEAR`, composto por regressão e busca de modelos. A implementação da regressão pode começar antes da busca, mas o corte é único porque a busca produz, compara e seleciona execuções da mesma família. Não se aceita busca Rust chamando regressão Python nem busca Python decidindo sobre resultados Rust no período autoritativo.

`report.generate` vem depois, pois sua evidência técnica e seu veredito documental exercitam fontes, conversores, veraPDF, armazenamento, selamento técnico atômico da `ReportVersion` e perfis próprios sem ampliar o escopo numérico. O worker de fatores fecha a retirada dos job types Python, mas continua rotulado como compatibilidade. As classes formais de recurso da ADR 0034 permanecem `numeric` e `documents`; elas não substituem os `AuthorityScope`s nem os grupos W1–W3.

O transporte genérico Rust pode ser construído uma vez e aprofundado por adapters de job type e de classe de recurso. Autoridade, shadow, evidência e retirement permanecem por grupo. O processo Python só recebe `RuntimeOperationallyRetired` quando todos os grupos tiverem `ScopeRetired`, sua imagem não puder receber novas claims e nenhuma operação de rollback, rota, principal ou reader operacional/produtivo exigir o processo executável. `ArchivalCustodyActive` pode conservar cápsula ou reader histórico isolado sem manter o processo produtivo.

### 7. A API migra da leitura isolada para os módulos produtores

A verificação pública é o primeiro escopo HTTP porque é uma leitura pequena, histórica e sem efeitos. Em seguida, a fundação protegida reproduz OIDC, seleção de organização, consulta/veredito de membership, papéis e RLS em Rust antes de qualquer rota tenant-scoped. W5 completa a evidência técnica e os vereditos aplicáveis desse substrato, mas não assume writes ou ownership de membership nem inventa um `AuthorityScope` sem tráfego observável; seu enforcement passa a ser exercido pelo primeiro grupo protegido em W6.

`MarketLibrary` precede `AppraisalCase` porque o caso consome uma cópia congelada das observações de mercado. `AuditedSample` pertence à escrita do caso e precede a execução linear. A API linear é dividida em dois grupos para evitar inversão de dependências: W9 ativa também a resolução e o snapshot de `NormativePolicy` ao produzir o comando canônico e as execuções; W10 publica evidência e decisões downstream.

`ProfessionalIdentity` precede a conclusão, mas só pode cortar separadamente depois que o callback in-process for substituído por outbox durável. `ProfessionalAppraisal` e as superfícies HTTP e de publicação de `Report` mudam juntas porque conclusão preparada, referência exata à `ReportVersion` previamente selada, manifesto final, assinatura, revisão e publicação formam a transação semântica de fechamento. W12 não reassume o selamento técnico pertencente a W2.

`MethodAssurance` vem depois dos produtores que julga. Ele conserva a separação entre fato técnico, qualificação, homologabilidade, aprovação institucional, release, claim e autoridade. Provisioning fica no final para não colocar Keycloak, e-mail e bootstrap no caminho crítico das verticais avaliativas.

### 8. A candidata técnica O1 é um marco, não uma declaração profissional

Depois de W13, o AIMOB pode produzir um pacote técnico candidato para LP-01 a LP-09 inteiramente pelos runtimes Rust, incluindo caso, amostra, execução, evidência, identidade, conclusão, documento, verificação e assurance. Esse marco exige a lane `promotion-readiness` técnica e os receipts aplicáveis.

Ele não significa validação profissional, homologabilidade, aprovação institucional, release, claim de conformidade com a NBR 14653 ou paridade declarada com outro programa de mercado. Esses predicados e atos exigem identidades, evidências e decisões próprias. O pacote técnico O1 completo e corrente é gate de entrada explícito de W14. W14 e W15 ainda são necessárias para retirar o servidor legado inteiro, mas não fazem parte da candidata técnica linear em si.

### 9. Testes deixam de pertencer à linguagem predecessora

A conversão separa três classes:

1. contratos, JSON Schemas, OpenAPI, vetores e testes black-box neutros executados contra predecessor e candidato;
2. testes Rust de domínio, aplicação, propriedades, adapters, segurança, banco, fila, documentos e recuperação;
3. testes transitórios do legado, mantidos enquanto o predecessor puder ser autoridade, shadow, reverse shadow ou rollback.

Um teste TypeScript ou Python não é traduzido mecanicamente quando sua observação pertence melhor a um contrato neutro. Um teste legado só é removido depois do `RetirementReceipt` do scope que protege; a mera existência do teste Rust não encerra a obrigação. Bun permanece autorizado para frontend, geração/verificação de contratos e runner local, mas não como runtime de regras ou efeitos server-side.

### 10. Banco e efeitos evoluem sem dual write

Cada vertical possui adapters e ownership explícitos sobre seu schema. A evolução usa `expand -> backfill -> contract` no mesmo PostgreSQL, com um único writer cercado por scope e epoch. Não há banco novo, sincronização bidirecional, dual write de negócio nem reconciliação baseada em “último registro”.

Expansões e backfills podem anteceder o corte; constraints destrutivas e drops ficam em W17. Todo writer confere o fence na mesma transação do fato e da outbox. Readers históricos usam discriminadores e versões exatos e nunca tentam parsers sucessivos para reinterpretar registros.

Comandos administrativos produtivos migram para CLI ou adapters Rust. TypeScript/Bun pode continuar orquestrando gates locais e projeções de contrato, mas não executa migration produtiva nem altera autoridade.

### 11. Paralelismo acelera construção, nunca autoridade

Podem avançar em paralelo depois de suas dependências:

- contratos, corpus, inventário de runtime e workspace Rust da fundação;
- implementação e testes de grupos independentes;
- qualificação e shadow isolados que não disputem banco, porta, corpus protegido, benchmark ou configuração ativa;
- construção da próxima onda enquanto a anterior observa.

Permanecem seriais:

- mudanças na autoridade canônica de schema, OpenAPI e manifests compartilhados;
- migrations e gates que compartilhem PostgreSQL, Compose, documentos ou ambiente de benchmark;
- integração de alterações concorrentes em `Cargo.lock`, manifests ou contratos centrais;
- freeze, drain, compare-and-swap, readback e smoke de autoridade;
- retirement de scope, retirement de runtime, remoção física e contração de schema.

Falha de uma onda não autoriza fallback automático. O lifecycle aplica suspensão, recovery forward, reativação do mesmo build ou rollback somente pelo envelope exato da ADR 0038.

### 12. O backlog preserva a ordem e os poderes

A especificação de execução mantém um ticket pai por fundamento ou `CutoverGroup` e explicita a cadeia de etapas. Os tickets iniciais da fundação são menores porque bloqueiam todas as ondas: inventário, schemas/manifests, runner/CAS, workspace Rust, contratos/vetores, OpenAPI, harness black-box, corpus/custódia, inventário de runtime, lifecycle e `aimob-migrate`.

Cada ticket referencia esta ADR e as ADRs específicas que o governam, possui critério de aceite verificável localmente e declara `Blocked by` também por dependência nativa do GitHub. Dúvida arquitetural genuinamente nova volta a um mapa Wayfinder; implementação não redecide as escolhas confirmadas.

O DAG foi materializado em [Spec: executar a migração incremental do AIMOB para Rust por ondas W0-W17](https://github.com/ale-arc/aimob-privado/issues/439), com 100 sub-issues, 333 dependências nativas, 66 tickets técnicos `ready-for-agent` e 34 atos `ready-for-human`. As únicas raízes livres são [F01 — Selar o inventário de AuthorityScopes e CutoverGroups](https://github.com/ale-arc/aimob-privado/issues/440) e [F04 — Criar a workspace Rust e os executáveis isolados](https://github.com/ale-arc/aimob-privado/issues/443). Essa frente inicial permite fechar inventário e toolchain em paralelo; nenhuma onda de autoridade está livre.

## Alternativas consideradas e recusadas

- **Big bang de NestJS e Python para Rust:** concentra riscos de contratos, dados, números, documentos, identidade e operação num único corte sem rollback calibrável.
- **Migrar a API antes dos workers:** mantém o maior risco numérico e documental escondido atrás de um host novo e posterga a prova da fila, do fence e da recuperação.
- **Migrar controllers na ordem dos diretórios atuais:** cristaliza acoplamentos do NestJS e não respeita ownerships nem transações do domínio.
- **Um microserviço por módulo ou método:** aumenta linguagens operacionais, contratos remotos e modos de falha antes de existir necessidade medida.
- **Proxy de cada rota Rust pelo NestJS:** mantém o predecessor no caminho de dados e confunde disponibilidade do proxy com autoridade.
- **Dual write ou banco paralelo:** cria dois sistemas de registro e uma reconciliação sem autoridade única.
- **Cortar regressão e busca de modelos separadamente:** permite combinações de cálculo e seleção que não foram qualificadas como conjunto.
- **Retirar testes quando o código Rust compila:** remove a única prova do predecessor antes do fim do shadow, rollback e custódia.
- **Manter os controles antigos com nomes novos:** faria receipts do lifecycle significarem apenas flags, logs ou intenções sem efeito operacional.
- **Declarar O1 ao concluir a API linear:** omite identidade profissional, conclusão, documento, verificação e assurance.
- **Usar a migração de fatores para declarar O2:** confunde compatibilidade do comportamento atual com paridade funcional e normativa completa.
- **Excluir código junto com o cutover:** destrói rollback, reverse shadow, reprodução histórica e evidência antes dos respectivos receipts.

## Consequências

### Benefícios

- Cada incremento mantém o produto implantável e um único dono por efeito.
- Os primeiros cortes exercitam fila, numérico e documentos antes da superfície HTTP mais ampla.
- A ordem segue dependências do domínio em vez da topologia acidental do NestJS.
- Gates, shadow, cutover, retirement e limpeza deixam de caber num ticket ambíguo.
- A retirada de Python e NestJS passa a ter prova negativa observável, não apenas ausência de imports.
- A candidata técnica O1 ganha uma linha de chegada precisa sem fabricar validação profissional nem aprovação institucional.
- Frontend e ferramentas continuam em TypeScript, reduzindo a diversidade a duas linguagens de aplicação e um banco.

### Custos

- W0 é extensa e precisa existir antes da primeira autoridade Rust de domínio ou API; a autoridade operacional de migrations é sua única exceção explícita.
- O período transitório conserva contratos neutros, testes de ambos os runtimes, shadow e capacidade de rollback.
- O backlog contém tickets operacionais e receipts que não entregam UI visível, mas evitam cortes irreversíveis sem prova.
- O mesmo PostgreSQL exige disciplina de ownership, migrations aditivas e serialização de gates.
- Runtimes podem continuar sob custódia por mais tempo que seu uso produtivo.

### Decisões posteriores

- Cada `WaveGateManifest` medirá e congelará duração, volume, lag, deadlines, RTO, budgets e limites aplicáveis antes do holdout.
- A evidência e a adjudicação de W7 decidirão se leitura e escrita de `AppraisalCase` são scopes independentes; falha da prova os reúne sem alterar o restante da ordem.
- A implementação definirá ports e schemas concretos dentro dos ownerships já escolhidos, sem mover a fronteira arquitetural.
- Validação profissional, homologabilidade, aprovação institucional, release e claims permanecem predicados ou atos posteriores e fora desta ADR.

Esta ADR especifica ordem, dependências, gates e critérios de retirada. Ela não cria workspace Rust, executáveis, schemas, scripts, bundles, evidências, validação, autoridade, release, migração produtiva ou exclusão de runtime.
