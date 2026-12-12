# ADR 0037: gates locais e prontidão da migração Rust

- Status: Accepted; estratégia de migração incremental substituída pela [ADR 0040](0040-reconstrucao-rust-supabase.md); topologia qualificada suspensa pela [ADR 0042](0042-arquitetura-offline-tauri-sqlite.md)
- Data: 2026-08-30
- Escopo: verificação local, qualificação técnica, evidências, segurança, desempenho e handoff para promoção das ondas que substituem NestJS/Python por Rust

> Atualização (2026-12-11, [#841](https://github.com/ale-arc/aimob-privado/issues/841)): a migração descrita aqui foi concluída e a [ADR 0042](0042-arquitetura-offline-tauri-sqlite.md) suspendeu a topologia que ela qualificava. A pasta `quality/` e os relatórios `docs/verification/rust-migration-*` citados abaixo saíram da `main`; estão preservados na branch `agents/arquitetura-execucao-congelada`. O texto da decisão segue como foi registrado.

## Contexto

A [ADR 0032](0032-rust-como-runtime-alvo-do-backend-e-do-motor.md) tornou Rust o destino de toda implementação server-side e condicionou a substituição de NestJS/Python a paridade demonstrada. A [ADR 0033](0033-protocolo-de-equivalencia-e-promocao-do-motor-rust.md) separou equivalência, qualificação e autoridade e exigiu um bundle imutável por escopo fechado. A [ADR 0034](0034-topologia-de-execucao-e-isolamento-dos-executaveis-rust.md) tornou plataforma, backend, paralelismo e perfil de execução dimensões qualificáveis. As ADRs [0035](0035-preservacao-historica-e-compatibilidade-na-migracao-rust.md) e [0036](0036-fronteira-documental-rust-e-adapters-externos.md) acrescentaram provas obrigatórias para história, banco, contratos e documentos.

Faltava transformar essas obrigações em um sistema local executável. O repositório possui comandos úteis, mas fragmentados:

- `bun run test`, `typecheck`, `lint` e `build` cobrem a workspace TypeScript, porém alguns usam `--if-present` e não provam sozinhos a completude do catálogo;
- `bun run test:python` depende de um caminho de virtualenv Windows e não fixa um lockfile único para a execução;
- `bun run test:postgres` é fail-closed, serial e forte em PostgreSQL/RLS, mas seus JUnit são temporários;
- bootstrap, smoke e benchmarks são comandos separados e não produzem um veredito agregado;
- não existe ainda workspace Rust, gate de formatação global, catálogo path-aware, SBOM ou bundle local endereçado por conteúdo;
- OpenAPI 3.1, schema neutro do resultado linear, corpus histórico completo e validação veraPDF fail-closed na imagem operacional ainda são lacunas conhecidas da baseline de compatibilidade.

GitHub Actions permanece desabilitado por política do repositório. Uma aprovação remota, um resumo manual ou uma execução verde isolada não pode substituir a prova local. Ao mesmo tempo, executar todas as integrações, documentos e benchmarks em toda pequena alteração tornaria o ciclo lento sem ampliar a certeza do escopo efetivamente modificado.

A decisão foi confirmada em sessão HITL de wayfinding em [Definir os gates locais e o critério de prontidão da migração](https://github.com/ale-arc/aimob-privado/issues/431). Ela define a forma executável dos gates e da evidência; não implementa o runner, não qualifica qualquer build e não decide shadow, cutover, rollback ou autoridade.

## Decisão

### 1. Gate local registra fatos; governança decide poderes

Um gate local possui quatro resultados possíveis:

| Resultado | Significado |
| --- | --- |
| `passed` | A obrigação identificada foi executada e satisfeita sob os inputs registrados. |
| `failed` | A obrigação foi executada e produziu divergência, achado bloqueante pela política versionada ou saída recusada. |
| `blocked` | A obrigação técnica não pôde ser julgada por dependência, ambiente, coletor automático ou evidência ausente. |
| `not_applicable` | A obrigação condicional foi formalmente julgada inaplicável, com razão, base, evidência e revisão registradas. |

Ausência, erro de coleção, zero testes, `skipped`, teste ignorado, timeout, OOM, crash ou saída que não possa ser interpretada nunca viram `passed`. Retry cria outra tentativa; não apaga a anterior.

Atos humanos posteriores ao fechamento técnico não são disfarçados de gates. A ausência de validador computacional, profissional habilitado ou autoridade institucional não impede o runner de constatar a completude estritamente técnica, mas bloqueia o veredito ou ato de governança que depende desse papel. A revisão independente de `not_applicable` é diferente: ela resolve a própria seleção técnica e precisa existir antes da execução; sem seu statement assinado, o gate permanece `blocked`. A ausência ou invalidade da atestação automática do próprio runner também deixa a evidência técnica incompleta.

O runner pode derivar somente:

- `change_verified`, para feedback satisfatório da lane rápida;
- `qualification_evidence_complete`, quando todos os gates técnicos aplicáveis de um escopo selado possuem evidência íntegra.

`qualified`, `homologable`, `promotion_ready`, `released`, `authoritative` e qualquer claim permanecem predicados distintos. Em particular, `qualification_evidence_complete` não substitui validação computacional independente, validação profissional, aprovação institucional ou release. Nesta ADR, `qualified` conserva o significado específico do escopo do motor definido pela ADR 0033; API, migrador, documentos e infraestrutura não recebem por analogia um estado genérico de qualificação.

`released` e `authoritative` também permanecem distintos, ainda que o protocolo posterior possa decidir que um único ato institucional assinado estabeleça ambos atomicamente. Esta precisão refina a redação da seção 6 da ADR 0033: até a decisão posterior, nem release implica ativação automática de autoridade nem autoridade pode ser inferida de presença, deploy ou tráfego.

### 2. Há três lanes locais, com poderes diferentes

| Lane | Entrada | Obrigação | Saída e limite |
| --- | --- | --- | --- |
| `change` | diff contra base declarada, inclusive árvore suja | gates rápidos selecionados por impacto, ampliados conservadoramente | feedback e `change_verified`; árvore suja nunca produz prova reutilizável |
| `qualification` | checkout limpo e isolado em commit exato + manifesto de escopo | catálogo integral aplicável ao escopo selado | bundle técnico content-addressed e, se completo, `qualification_evidence_complete` |
| `promotion-readiness` | manifesto da onda + bundles e decisões correntes | recomposição cumulativa, atualidade e gates operacionais próximos do corte | evidência para o protocolo posterior decidir `promotion_ready`; nunca ativa autoridade |

Os entrypoints públicos serão:

```text
bun run verify:change -- --base <commit-ou-ref>
bun run verify:qualification -- --scope <scope-manifest>
bun run verify:promotion -- --wave <wave-manifest>
bun run verify:evidence -- <bundle-ou-hash>
```

Os comandos emitem JSON validado e um resumo humano derivado. O resumo não é outra fonte da verdade.

### 3. Uma onda é um manifesto de escopos, não um status global do Rust

O `WaveGateManifest` lista:

- identidade e revisão da onda;
- escopos selados que ela agrega;
- contratos, perfis, ambientes e builds exatos;
- obrigações transversais e dependências entre escopos;
- bundles técnicos, atestações automáticas e decisões humanas requeridos por hash;
- gates de atualidade e operação que precisam ser repetidos antes da promoção.

Uma onda não fica pronta porque seus arquivos existem, porque o diff direto passou ou porque cada módulo declarou um booleano verde. Toda referência do manifesto precisa resolver para o mesmo conteúdo e continuar corrente.

O manifesto de aplicabilidade desta ADR seleciona gates técnicos; ele não decide a aplicabilidade profissional de um método. `MethodAssurance` continua proprietário da equivalência e do veredito `qualified` do motor, os módulos de domínio continuam proprietários dos seus vereditos, e o protocolo de promoção compõe somente referências assinadas. O runner e seu armazenamento de evidências não adquirem autoridade de domínio.

### 4. Aplicabilidade é versionada e fail-closed

O catálogo inicial distingue estas espécies de mudança:

```text
frontend_ts
server_ts_legacy
python_legacy
contracts
rust_api
rust_numeric
rust_documents
database
identity_security
infra
historical
docs_only
```

O `ChangeApplicabilityManifest` liga caminhos, schemas, contratos, perfis, artefatos e espécies de mudança aos gates. O diff fornece candidatos, não a decisão inteira: mudança em contrato, política, canonicalização, dependência ou perfil amplia todos os consumidores declarados mesmo que seus diretórios não tenham sido editados.

- caminho ou espécie desconhecidos selecionam a composição segura mais ampla;
- gate obrigatório sem executor, manifesto ou output fica `blocked`;
- `not_applicable` exige requisito identificado, razão tipada, base técnica ou normativa, evidência e `ApplicabilityReviewStatement` assinado por revisor independente do domínio afetado;
- o implementador não pode tornar sua própria obrigação inaplicável;
- uma guarda de completude compara catálogo, workspaces, crates, binários, suites, imagens e perfis com o disco; `--if-present` não constitui prova de completude.

### 5. O orquestrador é TypeScript/Bun e não possui semântica dos gates

O runner vive em `scripts/verification/` e usa TypeScript executado pelo Bun. Essa escolha não conserva TypeScript server-side: Bun continua sendo a toolchain do frontend e já está disponível antes de existir qualquer crate Rust.

O runner:

- lê e valida catálogos, políticas e manifests;
- calcula aplicabilidade e ordem de execução;
- invoca ferramentas diretamente, sem montar comandos por interpolação de shell;
- impõe timeout, isolamento, serialização e captura de output;
- produz manifests, hashes e resumos;
- não interpreta estatística, RLS, PDF/A ou outra semântica que pertence aos verificadores especializados;
- nunca corrige, formata ou reescreve o objeto sob verificação.

Comandos de correção como `format:write` são separados. Depois de qualquer correção nasce outra tentativa.

Arquivos executáveis e políticas ficam organizados assim:

```text
quality/
  schemas/
  gates/catalog.v1.json
  policies/
  waves/
  fixtures/
  signers/
scripts/verification/
.aimob/evidence/                 # CAS local, ignorado pelo Git
```

### 6. Paralelismo é permitido somente entre gates isolados

Formatação, lint, tipagem, análise estática, validação de schemas e testes puros podem executar em paralelo quando o catálogo comprovar que não compartilham estado mutável ou orçamento medido.

Executam serialmente por perfil:

- bootstrap, upgrade e integração PostgreSQL;
- Compose e stacks que disputem portas, volumes ou nomes;
- benchmarks e medições de CPU/memória;
- produção e validação documental;
- testes de crash, drenagem e recuperação;
- qualquer gate cujo perfil declare recurso exclusivo.

Executar acidentalmente dois gates exclusivos ao mesmo tempo invalida a tentativa; o resultado não é aceito com tolerância ampliada.

### 7. A matriz de ambiente separa feedback, portabilidade e destino produtivo

A lane `change` pode executar no host local. A lane `qualification` executa integralmente em Linux/Docker pinado e equivalente ao destino produtivo. Vetores de contratos, canonicalização, hashes, Unicode, números de fronteira e portabilidade rodam em Windows e Linux.

São perfis distintos:

```text
api
worker:numeric
worker:documents
migrate
```

Qualificar um perfil, target, backend ou modo de paralelismo não qualifica outro por herança. A configuração efetiva sanitizada, limites, target, plataforma, toolchain, CPU, memória e digests entram no manifesto.

Qualificação e promoção exigem:

- checkout limpo e isolado no commit exato;
- árvore identificada, incluindo inventário dos arquivos ignorados ou não rastreados que influenciem o build;
- `bun.lock`, `Cargo.lock` e `uv.lock` correntes e versionados;
- Bun, Rust, uv, Python transitório, ferramentas de análise e imagens pinados;
- instalações congeladas/locked, sem atualização implícita durante o gate.

### 8. Gates básicos cobrem todo runtime ainda elegível

#### TypeScript

O catálogo canônico inclui:

```text
bun install --frozen-lockfile
bun run format:check
bun run lint
bun run typecheck
bun run test
bun run build
```

Prettier pinado formata TypeScript, JavaScript, JSON e YAML. ESLint permanece responsável por lint e regras arquiteturais próprias do AIMOB. Arquivos gerados, corpora e cápsulas arquivísticas entram em exclusões explícitas, nunca em globs acidentais.

#### Python transitório

Cada projeto elegível usa uv e lockfile versionado. A forma mínima é:

```text
uv lock --check
uv sync --locked
uv run --locked ruff format --check <escopo>
uv run --locked ruff check <escopo>
uv run --locked pytest <escopo>
```

Ruff fica pinado. Analytics, reports e worker permanecem no catálogo enquanto produzirem fato oficial, servirem como referência shadow, forem destino real de rollback ou sustentarem reprodução histórica ainda operacional.

#### Rust

A workspace Rust usa uma única toolchain pinada para compilação, rustfmt e Clippy. A composição mínima é:

```text
cargo fmt --all --check
cargo check --workspace --all-targets --all-features --locked
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo test --workspace --all-features --locked --no-fail-fast
cargo test --workspace --all-targets --all-features --locked --no-fail-fast
cargo build --workspace --bins --release --locked
```

Código `unsafe` próprio é proibido por padrão. Uma necessidade demonstrada exige decisão arquitetural, escopo mínimo, invariantes e revisão especializada; não é uma allowlist silenciosa do lint.

Em todos os runtimes:

- formatação precisa produzir diff vazio;
- warnings são erros;
- falha, skip, ignore, suite vazia ou teste descoberto mas não executado bloqueiam;
- testes críticos de determinismo executam três vezes em processos limpos e exigem bytes, hashes e estados idênticos;
- percentual de cobertura de linhas pode ser diagnóstico, nunca substitui a matriz de obrigações, propriedades e condições de fronteira.

### 9. Contratos neutros e compatibilidade observável são gates próprios

O gate de contratos verifica:

- JSON Schemas Draft 2020-12 canônicos, referências e hashes;
- snapshot OpenAPI 3.1 e diff por método, rota, parâmetro, schema, status, erro, header, autenticação e content type;
- projeções TypeScript/Rust derivadas ou comprovadamente conformes;
- vetores positivos, negativos, nulos, omissos e de fronteira executados pelos dois runtimes;
- exatidão de enums, ordenação, decimais, timestamps, Unicode, filenames e demais representações observáveis;
- inexistência de decisões de domínio duplicadas em gerador, cliente ou adapter.

Uma mudança incompatível bloqueia a operação ou versão existente. Ela exige contrato/versionamento novo, decisão explícita e depreciação; publicar web e servidor juntos não constitui dispensa.

OpenAPI ausente bloqueia qualquer corte HTTP dependente. Schema neutro ausente bloqueia a vertical correspondente. A lacuna não bloqueia uma onda sem dependência comprovada, mas dependência desconhecida fica bloqueada.

### 10. PostgreSQL, RLS, migrações e fila usam ambiente descartável e serial

O gate de dados compõe, conforme o escopo:

- bootstrap de volume limpo pelo runner oficial;
- upgrade de todas as baselines históricas aplicáveis;
- manifesto, ordem, lacuna 036, checksums, ledger e exceção conhecida da migração 026;
- reconciliação pré/pós de tabelas, estados, chaves e referências;
- roles `aimob_api` e `aimob_worker` sem superuser ou `BYPASSRLS`;
- RLS habilitada e forçada, tenant fixado localmente na transação e ausência de contexto reutilizado pelo pool;
- matrizes positivas e negativas de tenant, membership, papel e operação;
- claim FIFO elegível, lease, heartbeat, idempotência, retry, cancelamento, crash e recuperação;
- `LISTEN/NOTIFY` indisponível com polling ainda corretivo;
- execução do futuro `aimob-migrate` preservando o protocolo AIMOB, não apenas o ledger do SQLx.

O banco é descartável, provisionado pelo mesmo caminho e com os mesmos papéis declarados pela topologia. Teste contra uma cópia produtiva não substitui a prova reprodutível e não é realizado pelo gate local.

### 11. Segurança e cadeia de fornecimento têm catálogo próprio

Trivy pinado verifica filesystem, `bun.lock`, lockfiles Python/Rust, segredos, vulnerabilidades, licenças, misconfiguration, imagens e SBOM CycloneDX. `cargo-deny` complementa o grafo Rust com advisories, licenças, bans/duplicações e fontes permitidas.

São objetos obrigatórios:

- código e lockfiles;
- imagens finais de `aimob-api`, `aimob-worker` e `aimob-migrate`;
- Gotenberg, veraPDF e demais adapters pinados usados pelo perfil;
- manifests Compose, Dockerfiles, usuário, capabilities, mounts, rede e configuração;
- SBOM, digest e relação entre binário, imagem, commit e manifesto de release;
- testes OIDC, RBAC, resolução de organização, RLS e least privilege.

Segredo detectado, licença proibida ou advisory produtivo ainda não analisado bloqueiam. Vulnerabilidade alta ou crítica não admite dispensa. Achado de severidade menor só pode seguir a trilha tipada prevista na política com análise de alcançabilidade, responsável independente, prazo e identidade exatos. A obrigação passa apenas se essa decisão estiver válida e todas as demais condições forem satisfeitas; ela não cria um quinto resultado nem um waiver do gate. Vencido o prazo, uma verificação corrente volta a bloquear, sem reescrever a tentativa histórica.

A base de advisories e a resolução de dependências precisam ter no máximo sete dias no instante da decisão de promoção. Atualizar a base cria nova tentativa, não reescreve o scan anterior.

### 12. Equivalência numérica segue a ADR 0033 e não se reduz ao Python

Para cada escopo numérico, o gate reúne:

- igualdade exata de estrutura, identidades, hashes, ordem, presença, estados, diagnósticos, falhas e decisões;
- comparação tolerada por família somente para grandezas contínuas;
- política calibrada e congelada antes do corpus holdout;
- casos dourados independentes, fórmulas, invariantes e propriedades metamórficas;
- matriz de cobertura por obrigação, incluindo limites e indisponibilidades;
- corpus real anonimizado por tipologia declarada;
- comparação diferencial com Python congelado como última camada, nunca oráculo único;
- execução separada por target, backend e configuração de paralelismo.

Os valores `1e-8` absoluto e `1e-9` relativo são somente ponto inicial de calibração. Alterar tolerância depois de observar o candidato cria política e qualificação novas. Qualquer `decision_boundary_conflict` bloqueia, ainda que os números isolados caibam na tolerância.

### 13. Benchmarks têm ambiente, amostragem e budgets versionados

Cada workload representativo registra dataset, seed, build, target, configuração, CPU, memória, backend, warmup, unidade de throughput e comando. A medição usa três aquecimentos e dez execuções válidas de baseline e candidato no mesmo ambiente pinado.

O gate registra duração e throughput por execução, memória de pico por execução, mediana, p90, máximo e amostras brutas. Nesta ADR, `cauda` significa p90. Na política inicial:

- mediana de duração não pode superar 110% da baseline equivalente;
- o maior pico de memória observado nas dez medições não pode superar 110% do maior pico da baseline equivalente;
- p90 de duração e p90 de memória não podem superar 120% das respectivas baselines;
- throughput precisa satisfazer o piso absoluto versionado do perfil e, quando houver comparação relativa, o piso congelado antes do holdout;
- limites absolutos do perfil continuam obrigatórios mesmo quando a comparação relativa passa.

Máquina, quota, toolchain, dataset, unidade ou piso de throughput incompatíveis ou ausentes tornam a comparação `blocked`. Um budget diferente precisa ser justificado e congelado antes do holdout; não é ajustado até o candidato passar.

### 14. Documentos exigem equivalência semântica, estrutural e visual

O corpus documental cobre `full`, `simplified` e `projection`, Unicode, formatação brasileira, tabelas, figuras, ausência numérica, falhas de adapter e limites. O gate exige:

- fatos, textos, números, ordem e estrutura esperados;
- DOCX byte-determinístico em repetições do mesmo `ReportRenderingProfile`;
- OPC/OOXML válido, sem macro, vínculo externo ou recurso faltante;
- ausência de conteúdo cortado, overflow, substituição de fonte, imagem ausente ou paginação inválida;
- diff visual sob limite calibrado e pré-registrado por perfil, nunca ampliado depois do holdout;
- PDF/A-2b validado sobre o PDF exato pelo veraPDF pinado;
- receipt estruturado, raw report, hashes e proveniência da ADR 0036;
- falha fechada quando conversor, fonte, ruleset, validador ou evidência estiver ausente ou incompatível.

Hash de PDF entre plataformas não é oráculo universal. Semântica e estrutura são exatas; diferenças visuais só existem dentro da política selada.

### 15. Compose, readiness, smoke e recuperação exercitam processos reais

`docker compose config` continua sendo gate estático, mas não basta para qualificação. A lane integral constrói e inicia as imagens pinadas e verifica, por perfil:

- health e readiness sob as credenciais corretas;
- ausência de segredo/default proibido e bind público indevido;
- configuração efetiva e allowlist de claims;
- PostgreSQL, ArtifactStore, Gotenberg, veraPDF e demais adapters obrigatórios;
- restart e perda de dependência recuperável;
- pelo menos um encerramento gracioso e um crash forçado por processo/perfil, sob a semântica própria de cada executável;
- na API, drenagem, reinício e ausência de efeito oficial duplicado;
- nos workers, expiração e recuperação de lease, heartbeat, idempotência e retomada elegível;
- no migrador, advisory lock, rollback transacional, ledger e reexecução segura após interrupção;
- nenhum fato oficial duplicado, transição terminal fabricada ou fallback silencioso.

O smoke rápido usa autenticação por headers somente no ambiente de desenvolvimento e percorre a vertical sintética. O smoke de `promotion-readiness` usa OIDC institucional e percorre caso, evidências, amostra, execução, decisão, relatório, revisão, aprovação, verificação pública, hashes e auditoria. Compose, adapters e smoke operacional são repetidos nas 24 horas anteriores à decisão de promoção.

Startup, readiness, pools, claims, heartbeats, execução ponta a ponta do job, subprocessos, drenagem e recuperação possuem budgets explícitos por perfil, derivados de medição anterior à qualificação. Default invisível, espera infinita, timeout ou OOM bloqueiam.

### 16. Compatibilidade histórica possui corpus e manifesto pré/pós

O gate histórico cobre protocolos, famílias de canonicalização/hash, Unicode, números de fronteira, bancos, resultados, eventos e artefatos. Ele prova:

- leitura pelo discriminador e leitor exatos, sem tentativa sucessiva de parsers;
- distinção entre protocolo superado legível, selo superado, registro opaco, fato supersedido, indisponibilidade e falha de integridade;
- preservação byte a byte de artefatos e referências;
- continuidade de cadeias e pontes entre famílias;
- reconciliação de contagens, vínculos e hashes no manifesto pré/pós-corte;
- recusa estável das operações que exigem semântica ausente.

O runtime Rust nunca se anuncia como produtor histórico Python. Registros não são reserializados ou rehashados para fazer o gate passar.

### 17. O bundle técnico é canônico, content-addressed e verificável

O manifesto canônico, validado por JSON Schema Draft 2020-12, registra no mínimo:

```text
schemaVersion, lane, attemptId, createdAt
repository, commit, treeHash, cleanTree
baseRef, changedPaths, changeKinds, applicabilityManifestHash
scopeManifestHash ou waveManifestHash
host, target, profiles, toolchains, imageDigests, effectiveConfigHash
gates: id, version, applicability, command, startedAt, duration, result
outputs: mediaType, size, sha256, protectedRef
protectedInputs: mediaType, size, sha256, protectedRef, classification, provenanceHash, authorizationRef
blockers, divergences
notApplicableDecisions: gateId, gateVersion, reason, basisHash, evidenceHashes, applicabilityReviewStatementHash
```

`technicalBundleHash` é SHA-256 da representação `canonicalizeUtf8Ordinal` do manifesto técnico, excluindo somente o próprio campo. A família de hash é identificada e versionada. Outputs brutos e corpora protegidos são referenciados por tamanho, media type e SHA-256; toda leitura recalcula e compara. Classificação, proveniência e autorização são obrigatórias para inputs protegidos, sem expor PII no manifesto sanitizado.

Schemas, catálogo, políticas, fixtures sintéticas e resumos sanitizados ficam no Git. Outputs pesados e corpora protegidos ficam em CAS de qualificação separado do `ArtifactStore` produtivo. O adapter inicial é filesystem local em `.aimob/evidence/`, com cópia protegida para a custódia exigida. O gate nunca recebe credencial do armazenamento produtivo de laudos.

Corpus real permanece criptografado, controlado e fora do Git. Logs e bundles públicos usam allowlist e não carregam tokens, documentos, payload completo ou PII.

### 18. Atestações automáticas e humanas são destacadas, encadeadas e segregadas

O runner produz uma `RunnerAttestationStatement` canônica e assinada que liga `technicalBundleHash`, `attemptId`, comando, identidade e hash da versão do runner, ambiente, instante e `signerRegistryHash`. A identidade automática possui chave própria no registro e não pode representar papel humano. Sem essa atestação válida, o runner não deriva `qualification_evidence_complete`.

Antes da execução, cada decisão `not_applicable` produz um `ApplicabilityReviewStatement` canônico e assinado que liga manifesto de aplicabilidade, escopo ou onda, gate e versão, razão, base, evidências, identidade independente, instante e `signerRegistryHash`. Seu envelope e assinatura SSH são inputs do manifesto técnico. Sem eles, a obrigação fica `blocked`; esse revisor não assina um veredito posterior sobre o próprio bundle.

Cada ato humano produz uma `HumanAttestationStatement` canônica contendo ao menos `schemaVersion`, namespace `aimob-qualification`, `technicalBundleHash`, hash do manifesto de escopo ou onda, ato, decisão/veredito, papel, identidade, `rationaleHash`, instante, `signerRegistryHash` e hashes das atestações pré-requisito. A assinatura SSH cobre os bytes canônicos do statement inteiro; o `attestationStatementHash` cobre statement e assinatura destacada.

Um `AssurancePackageIndex` canônico ordena `technicalBundleHash`, `runnerAttestationHash` e os `humanAttestationHashes`; seu `assurancePackageHash` exclui apenas o próprio campo. Novos atos criam outro índice raiz sem modificar o bundle técnico nem qualquer atestação anterior. Assim, o pacote de qualificação da ADR 0033 continua imutável e content-addressed, inclui decisões assinadas e não forma ciclo de hashes.

O registro versionado em `quality/signers/` conserva chaves públicas autorizadas por papel, validade e revogação. Toda verificação resolve o `signerRegistryHash` exato e julga a autorização no instante assinado. Mudar signatários exige ato institucional e não torna retroativamente confiável uma assinatura que não era válida naquele instante.

Os papéis são:

1. implementador, que identifica o candidato e seus limites;
2. validador computacional independente, que julga o bundle exato;
3. profissional habilitado, quando o escopo envolve semântica de método ou documento profissional;
4. autoridade institucional, que posteriormente decide release.

As identidades são distintas para esses atos. Assinatura ausente ou inválida não é substituída por nome em JSON, comentário, label ou placeholder. Com a atestação automática válida, o runner ainda pode declarar `qualification_evidence_complete` quando os gates técnicos passarem; a ausência humana bloqueia o ato correspondente. Para o motor, falta do validador mantém o escopo não qualificado; para os demais escopos, não se inventa `qualified`, e a onda permanece sem o veredito de domínio ou sem `promotion_ready` exigido.

### 19. Evidência só é reutilizada por identidade completa

Um gate pode reaproveitar evidência quando todos os inputs que declarou conservarem os mesmos hashes: código, árvore, schema, contrato, perfil, política, toolchain, dependência, imagem, configuração, plataforma, corpus e verificador. Dependência desconhecida invalida conservadoramente.

Evidência determinística não expira por calendário enquanto a identidade permanecer corrente. Evidência que consulta estado mutável obedece sua janela:

- vulnerabilidades, dependências e licenças: no máximo sete dias para promoção;
- Compose, adapters, readiness e smoke: no máximo 24 horas;
- credencial, disponibilidade e fence necessários ao corte: verificação no próprio protocolo de promoção.

Cada tentativa é imutável. Crash, timeout, flake ou discrepância permanecem visíveis. Uma nova tentativa só pode qualificar depois que a causa foi diagnosticada e a obrigação inteira foi executada; “passou no retry” não é classificação de causa.

### 20. Retenção distingue feedback, falha e prova sustentadora

- outputs da lane `change`: 90 dias;
- tentativas de qualificação ou promoção malsucedidas: um ano;
- bundles de qualificação bem-sucedidos e bundles completos de `promotion-readiness`, inclusive os ainda aguardando decisão ou que não resultem em release: enquanto qualquer registro, decisão, autoridade, reprodução, revisão pendente ou obrigação institucional depender deles, somado ao prazo jurídico aplicável;
- releases, manifests de corte e cápsulas: sob a mesma regra de dependência e prazo jurídico;
- eliminação: fluxo explícito, auditado e incapaz de parecer corrupção ou rehash.

A retenção não autoriza colocar corpus real no Git nem conservar segredo encontrado no próprio relatório de scanner.

### 21. Não há waiver de gate obrigatório

Um gate obrigatório falho não recebe override verde. Quando a organização conclui que a régua estava errada, ela altera explicitamente contrato, política, tolerância, budget ou escopo, publica outra versão e repete a qualificação aplicável. `not_applicable` só representa ausência real de aplicabilidade; não é nome alternativo para dispensa.

Vulnerabilidade alta/crítica, conflito decisório, falha de integridade, divergência de contrato, RLS não comprovada, veraPDF ausente ou histórico reinterpretado permanecem bloqueantes para a evidência técnica. Revisão independente de `not_applicable` ou atestação automática ausente bloqueia `qualification_evidence_complete`; validador, profissional ou autoridade obrigatórios ausentes depois do fechamento técnico bloqueiam o veredito ou ato de governança correspondente, sem fabricar falha técnica nem aprovação.

### 22. A lane de promoção entrega evidência ao protocolo posterior

Esta ADR define os inputs, a atualidade e a integridade que o protocolo de promoção consumirá. Ela não define:

- volume ou duração de shadow;
- janela de corte e drenagem entre runtimes;
- procedimento concreto de rollback e avanço de epoch;
- critérios de retirada definitiva do runtime anterior;
- ato institucional que cria `promotion_ready`, `released` ou `authoritative`.

Essas decisões pertencem a [Definir shadow, promoção, rollback e retirada dos runtimes antigos](https://github.com/ale-arc/aimob-privado/issues/432).

Esse protocolo também decidirá se release e ativação de autoridade ocorrerão em atos temporais separados ou em um único ato atômico com dois predicados explícitos. Até lá, um não é consequência automática do outro.

NestJS ou Python só saem do catálogo quando o escopo Rust for autoritativo, o destino de rollback não depender mais deles e leitores ou cápsulas históricas restantes estiverem formalmente sob custódia. Traduzir testes não encerra essas obrigações.

## Matriz inicial das lanes

| Família de gate | `change` | `qualification` | `promotion-readiness` |
| --- | --- | --- | --- |
| Formatação, lint, type/check | afetado + guardas | workspace integral aplicável | corrente por hash |
| Testes unitários, propriedades e contratos | afetados + consumidores | integrais por runtime/escopo | bundles correntes |
| Build e imagens | quando afetados | release, bins e imagens finais | digests do candidato |
| PostgreSQL/RLS/migrações | testes afetados quando isoláveis | bootstrap, upgrades e matriz serial | manifesto pré-corte corrente |
| Segurança e supply chain | diff/lockfiles afetados | repo, dependências, imagens e SBOM | base com até sete dias |
| Equivalência numérica | vetores afetados | matriz, calibração congelada e holdout | bundle qualificado corrente |
| Benchmarks | somente micro/guardas rápidas aplicáveis | workloads representativos | budget e ambiente correntes |
| Documentos | contratos e testes puros afetados | corpus, adapters e veraPDF real | adapters/smoke com até 24 horas |
| Compose/readiness/recuperação | validação estática afetada | stack e falhas por perfil | ensaio operacional corrente |
| Smoke | sintético quando a vertical for afetada | vertical completa aplicável | OIDC institucional em até 24 horas |
| Compatibilidade histórica | vetores afetados | corpus e manifesto pré/pós | custódia e rollback legíveis |

## Lacunas que permanecem bloqueantes

No momento desta decisão:

- não existe workspace ou binário Rust a qualificar;
- o orquestrador, schemas e catálogos desta ADR ainda não existem;
- a API atual não possui snapshot OpenAPI 3.1 canônico completo;
- a regressão linear não possui schema neutro de resultado completo;
- o corpus histórico controlado ainda não cobre todos os hashes, resultados e artefatos;
- a imagem operacional do worker não comprova veraPDF fail-closed;
- nenhuma equivalência Rust foi demonstrada para contratos, motor, banco, fila, segurança, documentos ou desempenho.

Essas lacunas não são convertidas em evidência pela publicação desta ADR. Cada uma bloqueia todo escopo que dela dependa.

## Alternativas consideradas e recusadas

- **Reativar GitHub Actions:** contraria a política operacional e não resolve a necessidade de prova local reproduzível.
- **Uma suite monolítica para toda alteração:** aumenta o tempo de feedback e incentiva omissões informais sem acrescentar escopo à prova integral.
- **Comandos escolhidos manualmente pelo implementador:** não demonstra aplicabilidade nem completude.
- **Um booleano `ready`:** mistura fato técnico, qualificação, homologabilidade, release e autoridade.
- **`--if-present` como composição:** transforma a ausência de um gate em sucesso silencioso.
- **Runner em PowerShell e Bash:** duplicaria a política entre sistemas; `xtask` Rust não existe no início da migração e manteria duas autoridades durante o bootstrap.
- **Executar tudo em paralelo:** contamina banco, portas, documentos e benchmarks. Executar tudo em série desperdiça independência real dos gates puros.
- **Retry automático até verde:** apaga a instabilidade que a qualificação precisa explicar.
- **Cobertura de linhas como critério suficiente:** não prova família, limiar, falha, indisponibilidade ou invariante.
- **Python como oráculo:** permite erro comum às duas implementações.
- **Hash idêntico de PDF entre plataformas:** exige uma estabilidade que LibreOffice não promete e confunde bytes com equivalência documental.
- **Scanner único sem política Rust específica ou muitos scanners redundantes:** perde fontes/bans do grafo Rust ou multiplica achados sem ownership claro.
- **Guardar todo bundle no Git:** expõe corpus e infla o repositório; manter tudo temporário elimina custódia e reprodução.
- **Assinatura textual ou aprovação em comentário:** não vincula identidade ao hash exato do pacote.
- **Waiver institucional:** muda retroativamente o sentido de `passed`; uma divergência aceita precisa gerar outra política e qualificação.

## Consequências

### Benefícios

- Feedback rápido e prova integral deixam de competir no mesmo comando.
- Todo skip, omissão, ambiente e dependência passa a ter estado verificável.
- TypeScript, Python transitório e Rust compartilham uma governança sem compartilhar semântica de domínio.
- A qualificação fica reproduzível por commit, plataforma, perfil, toolchain, corpus e hash.
- Banco, segurança, números, documentos, operação e história deixam de ser anexos manuais do teste unitário.
- O protocolo de promoção recebe uma entrada fechada sem ganhar autoridade por acidente.

### Custos

- A primeira onda precisa implementar o orquestrador, schemas, catálogo, CAS e políticas antes de poder qualificar código Rust.
- OpenAPI, contratos neutros, corpora, adapters e imagens atuais precisarão fechar suas lacunas.
- A qualificação integral consome tempo de máquina, armazenamento protegido e participação de responsáveis independentes.
- Findings, flakes, toolchains e bases de advisories exigem manutenção explícita; nenhuma ferramenta remota esconderá esse trabalho.

### Decisões posteriores

- A issue de promoção decidirá shadow, cutover, rollback, epochs e retirada.
- A ordem das ondas decidirá quais manifests concretos e quais gates são implementados primeiro.
- Valores operacionais ainda inexistentes para pools, deadlines e drenagem serão medidos e congelados no perfil correspondente antes da sua qualificação; esta ADR define o processo e proíbe defaults implícitos.
- O adapter durável concreto do CAS de qualificação pode evoluir quando houver necessidade de retenção compartilhada, preservando a interface filesystem e a identidade por conteúdo.

Esta ADR registra a política e a interface dos gates. Ela não cria scripts, dependências, imagens, bundles, assinaturas, dados, validação profissional, release ou autoridade.
