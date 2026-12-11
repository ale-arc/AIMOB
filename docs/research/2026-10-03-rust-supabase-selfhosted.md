# Pesquisa: fundação Rust e Supabase self-hosted no AIMOB

> Atualização: a proposta foi implementada localmente no Docker Desktop em 2026-10-03. A decisão vigente é a ADR 0040 e o estado confirmado está em `docs/verification/rust-supabase-rebuild.md`. Esta nota conserva o raciocínio da investigação inicial; alternativas e descrições do predecessor não descrevem o runtime ativo.

- Data: 2026-10-03.
- Base local inspecionada: `main`, commit `b121901b8706c1d01017f8896440a023c5e77253`.
- Escopo: viabilidade e arquitetura proposta; nenhuma configuração, código ou ADR foi alterada. Não houve benchmark, deploy ou prova de produção.
- Premissa atualizada pelo usuário: o AIMOB ainda não funciona como produto e pode ser reconstruído com instalação nova, sem preservar dados existentes nem compatibilidade técnica com os runtimes anteriores. As regras de negócio continuam sendo a referência da reconstrução.

## Conclusão

É viável usar Rust como implementação da aplicação e Supabase self-hosted como plataforma de PostgreSQL, autenticação e armazenamento. Com a nova premissa do usuário, a recomendação passa a ser reconstruir a fundação: monólito modular Rust, instalação Supabase nova, schema inicial novo e contratos HTTP desenhados para o produto. Reaproveitar regras e implementações úteis não obriga a manter a estrutura técnica atual. Esta é uma proposta, não o estado implementado.

O ganho esperado é reduzir ecossistemas mantidos no código próprio do servidor. Supabase continua sendo um conjunto de serviços: não equivale a um binário nem garante menos containers, menor memória ou menor custo operacional. Essas conclusões exigem medir uma composição concreta.

## Compatibilidade com o repositório

As [ADR 0032](../adr/0032-rust-como-runtime-alvo-do-backend-e-do-motor.md) e [ADR 0034](../adr/0034-topologia-de-execucao-e-isolamento-dos-executaveis-rust.md) já adotam Rust, PostgreSQL/PostGIS e executáveis separados `aimob-api`, `aimob-worker` e `aimob-migrate`. React/TypeScript permanece no frontend. A [ADR 0036](../adr/0036-fronteira-documental-rust-e-adapters-externos.md) conserva Gotenberg/LibreOffice e veraPDF como ferramentas externas sob orquestração Rust.

A dispensa de dados existentes altera a estratégia incremental das ADRs 0032 e 0035 e os mecanismos de transição das ADRs 0038 e 0039. Na reconstrução, esses mecanismos deixam de ser requisitos de compatibilidade. As ADRs aceitas ainda precisam ser reconciliadas quando a arquitetura nova for formalizada; esta nota explicita o conflito sem substituí-las silenciosamente.

## Reconstrução com instalação nova

### Preservar o domínio

- Isolamento por organização, vínculos e papéis, independentemente do provedor de login.
- Avaliandos com identidade própria, amostra auditável, rascunho confirmado e snapshot imutável.
- Métodos, transformações, diagnósticos, disponibilidade numérica e regras normativas fundamentadas.
- Separação entre resultado do motor, decisão profissional, revisão, aprovação e claim.
- Referências explícitas de caso/avaliando/execução, autoria, justificativas e integridade dos documentos novos.
- Casos dourados independentes e testes de invariantes. Testes acoplados à implementação antiga podem ser substituídos; preservar testes úteis não significa preservar o comportamento de bugs.

### Dispensar a compatibilidade antiga

- Importação de usuários, documentos, resultados e bancos existentes.
- Reexecução das 80 migrations antigas e preservação do ledger anterior.
- Contratos HTTP, schemas e formatos persistidos antigos que só existiam para compatibilidade.
- Shadow entre runtimes, reverse shadow, cutover groups, epochs de transição, lifecycle dedicado e capsules de rollback NestJS/Node/Python.
- Equivalência exata às required actions e à contingência de senha temporária do Keycloak; redesenhar o acesso segundo necessidades reais do produto e recursos do Supabase Auth.

A dispensa de dados anteriores não dispensa integridade, auditoria ou recuperação dos dados criados pela nova versão. Não foi executada exclusão de banco, arquivos ou código nesta análise.

### Fundação mínima proposta

- Uma workspace Rust, com poucos crates: domínio/motor sem dependência de rede, infraestrutura compartilhada e os pontos de entrada necessários. Não criar um crate ou processo por método.
- API e worker como processos separados para isolar HTTP de cálculo e conversão documental; migrações como comando administrativo one-shot. Um controlador de transição entre runtimes deixa de ser necessário.
- Axum/Tokio/SQLx como candidatos de implementação coerentes com o desenho Rust já pesquisado; fechar versões e dependências durante a implementação.
- Um banco Supabase com schema de domínio privado, papéis restritos e RLS; Auth para credenciais e Storage privado para bytes.
- Fluxo de login novo com Supabase Auth e adapter de frontend adequado, sem depender do contrato Keycloak anterior.
- Fila durável PostgreSQL com claim, lease, tentativas, heartbeat e idempotência; usar o desenho existente como referência, simplificando sua implementação e removendo controles exclusivos da migração.
- Migrações SQL novas com um único executor. O ledger e o migrador anteriores não são requisitos; SQLx pode executar a nova sequência, sujeito aos checks locais do projeto.
- React/TypeScript e recursos visuais úteis como base recomendada para a interface; preservação de telas ou fluxos específicos ainda não é uma obrigação de compatibilidade.
- Gotenberg/veraPDF, SMTP, Docker Compose e HTTPS como auxiliares. Serviços Supabase não usados ficam desativados conforme dependências da versão escolhida.

No checkout, [Compose](../../compose.yaml) ainda declara API NestJS e worker Python; os `main.rs` da API e worker expõem qualificação e scaffold; o dispatcher Python recusa todos os tipos. A workspace já contém implementações Rust, mas esse wiring não prova operação completa. A proposta Supabase não resolve automaticamente essa divergência.

## Composição recomendada

| Capacidade | Proposta | Razão |
| --- | --- | --- |
| Aplicação, cálculo, autorização e documentos | Rust, com API e worker separados | Preserva ownership e isolamento operacional das ADRs |
| Banco | PostgreSQL do Supabase com PostGIS compatível | Mantém SQL, transações, RLS, fila/outbox e auditoria |
| Identidade | Supabase Auth | Pode concentrar login, sessões e administração de credenciais |
| Arquivos | Supabase Storage privado | Implementa o adapter de bytes sem mudar a identidade documental |
| REST automático | PostgREST interno, conforme dependências | Não usar CRUD automático como autoridade de domínio |
| Operação do banco | Studio e postgres-meta protegidos | Ferramentas administrativas, não caminho de negócio |
| Rede | Gateway Supabase e um proxy TLS | Rotas, callbacks e transporte HTTPS |
| Documentos | Gotenberg e veraPDF no perfil documental | Exigência local de conversão e conformidade |
| E-mail | SMTP | Convites, recuperação e avisos institucionais |

O Compose oficial consultado usa `STORAGE_BACKEND: file`; Storage depende de PostgreSQL, PostgREST e imgproxy. Portanto, retirar PostgREST exige verificar as dependências reais da versão escolhida, mesmo quando Rust não usa sua API para dados do domínio. [Fonte: Compose oficial](https://raw.githubusercontent.com/supabase/supabase/master/docker/docker-compose.yml).

O guia Docker permite retirar Realtime, Storage, imgproxy ou Edge Runtime quando não utilizados; logs/analytics são opcionais. Na proposta AIMOB, Storage permanece, transformação de imagens pode ficar desativada, Realtime e Edge Functions ficam fora da fundação inicial. Supavisor pode ser dispensado quando os processos usam conexão direta com pools limitados; Studio/meta podem ser perfil administrativo. Ajustar dependências e healthchecks é parte da qualificação dessa composição. O guia atual usa Envoy como gateway padrão, com Kong em override, e indica 4 GB/2 cores mínimos e 8 GB+/4 cores+ recomendados para o conjunto, não como dimensionamento comprovado para AIMOB. [Fontes: Docker](https://supabase.com/docs/guides/self-hosting/docker), [acesso PostgreSQL](https://supabase.com/docs/guides/self-hosting/accessing-postgres).

## Banco e acesso Rust

Supabase continua oferecendo PostgreSQL acessível pelo protocolo normal. SQLx é uma opção já prevista na fundação arquitetural, não uma dependência presente demonstrada nesta inspeção. A API deve usar `aimob_api`, o worker `aimob_worker` e o migrador sua credencial exclusiva. Não conectar domínio como `postgres`, proprietário das tabelas ou papel com `BYPASSRLS`: esses privilégios podem contornar RLS. [Fontes: conexões self-hosted](https://supabase.com/docs/guides/self-hosting/accessing-postgres), [RLS PostgreSQL](https://www.postgresql.org/docs/current/ddl-rowsecurity.html).

Verificar token não preenche contexto SQL automaticamente em uma conexão Rust. Manter resolução de organização autorizada e contexto local à transação; policies baseadas em `auth.uid()` requerem contexto de claims explícito. A implementação nova pode escolher seus nomes e contratos sem preservar a variável antiga. Não expor schemas de domínio no Data API por conveniência. PostGIS é suportado; validar imagem, versão, schema, tipos espaciais e a nova migration inicial em banco vazio. [Fonte: PostGIS](https://supabase.com/docs/guides/database/extensions/postgis).

Para o listener da fila e para advisory lock do migrador, manter conexão direta ou sessão dedicada. Transaction pooling não suporta `LISTEN/NOTIFY` nem locks de sessão; SQLx oferece `PgListener`. Conexões internas Docker não precisam de porta PostgreSQL pública. [Fontes: modos de conexão](https://supabase.com/docs/guides/self-hosting/accessing-postgres), [SQLx PgListener](https://docs.rs/sqlx/latest/sqlx/postgres/struct.PgListener.html).

Criar uma sequência de migrations nova, com um único executor e credencial administrativa separada. O ledger anterior não precisa ser reproduzido. A fila `background_jobs` antiga documenta semântica útil: claim, lease, heartbeat, cancelamento e idempotência. Essa semântica pode ser implementada de forma mais simples na instalação nova. Supabase Queues usa `pgmq`, mas adotar Supabase não exige usar essa extensão. Entrega de mensagem não assegura execução única de efeitos externos. [Fonte: Queues](https://supabase.com/docs/guides/queues); [referência de semântica AIMOB](../adr/0034-topologia-de-execucao-e-isolamento-dos-executaveis-rust.md).

## Auth e retirada do Keycloak

Auth dispõe de senha, links, convites e APIs administrativas; há configuração explícita self-hosted para provedores OAuth/OIDC e SAML. A documentação também descreve modo OAuth 2.1 Server com discovery, UserInfo e ID tokens. Isso supera a mera emissão de JWT, mas não demonstra sozinho compatibilidade desse modo no snapshot self-hosted escolhido. [Fontes: Auth](https://supabase.com/docs/guides/auth), [Custom OIDC self-hosted](https://supabase.com/features/custom-oidc-providers), [SAML self-hosted](https://supabase.com/docs/guides/self-hosting/self-hosted-saml-sso), [OAuth Server](https://supabase.com/docs/guides/auth/oauth-server).

A `IdentityProviderPort` anterior serve como inventário de necessidades, não como interface obrigatória da reconstrução. Definir o fluxo novo de criação, convite, desativação, reativação e recuperação; aproveitar os recursos nativos do Supabase Auth. Supabase documenta convite e `ban_duration`/remoção do ban. A equivalência à senha temporária e required actions do Keycloak deixa de ser requisito; acesso revogado, tokens ativos, expiração e conclusão de convite continuam precisando de comportamento definido e testado. [Fontes: convite](https://supabase.com/docs/reference/javascript/auth-admin-inviteuserbyemail), [admin Auth](https://raw.githubusercontent.com/supabase/auth/master/README.md).

Criar usuários novos, sem mapa de subjects históricos. Vínculos e papéis continuam sendo dados de domínio; os nomes das tabelas podem mudar. Organização ativa pertence à sessão AIMOB e identidade profissional continua independente do login. Usar a integração Supabase Auth adequada no frontend; `oidc-client-ts` não precisa ser preservado.

## Storage, custódia e backups

Storage aceita backend local `file` ou S3; MinIO não é obrigatório. Disco local reduz serviços em uma instalação única, mas réplicas precisam de acesso coerente aos mesmos objetos. Backend S3 externo é uma opção posterior, com dependências e custos próprios. [Fontes: configuração Storage](https://supabase.com/docs/guides/self-hosting/storage/config), [Compose oficial](https://raw.githubusercontent.com/supabase/supabase/master/docker/docker-compose.yml).

Bucket privado e chave por hash não asseguram imutabilidade. Rust conserva SHA-256 dos bytes, publicação após validação e vínculo transacional; impede sobrescrita/deleção de evidências seladas; verifica downloads. URLs assinadas dependem das garantias de checksum/versionamento da ADR 0036. Storage possui operações de exclusão e metadados separados dos bytes: imutabilidade arquivística continua requisito da aplicação e da política de custódia. [Fonte: exclusão Storage](https://supabase.com/docs/guides/storage/management/delete-objects).

Self-hosting transfere para a equipe upgrades, segurança, manutenção e recuperação. Não inclui backups/PITR gerenciados, branching, Management API e algumas capacidades cloud. O updater não faz backup dos dados. Planejar recuperação conjunta de banco completo (incluindo Auth e metadados Storage), objetos, configuração, chaves de assinatura/segredos e roles; manter cópias externas e testar restauração com hashes/documentos gerados pela nova versão. Backup PostgreSQL contém metadados Storage, não objetos. [Fontes: limites self-hosted](https://supabase.com/docs/guides/self-hosting), [updater](https://supabase.com/docs/guides/self-hosting/updating), [distinção banco/objetos](https://supabase.com/docs/guides/platform/backups).

## Sequência proposta

1. Formalizar a reconstrução e reconciliar ADRs: instalação vazia, dados antigos dispensados, domínio preservado e compatibilidade técnica antiga dispensada.
2. Construir a fundação Rust + Supabase: configuração, migrations novas, login, organizações, papéis, RLS e Storage privado.
3. Entregar uma jornada completa: criar caso e avaliando, confirmar amostra, executar regressão real no worker, consultar resultado e diagnósticos.
4. Acrescentar decisão profissional, documentos, revisão e publicação, com hashes e referências exatos.
5. Expandir métodos e governança conforme prioridades do produto; medir recursos, falhas e restauração e comprovar os gates localmente.

O aceite principal passa a ser uma jornada nova integrada de ponta a ponta, sustentada por regras e casos dourados, sem depender de receipts de migração ou de paridade com os runtimes anteriores.
