# Pesquisa prática: runtime Supabase reduzido no Docker Desktop

> Implementação confirmada: `compose.yaml`, `infra/supabase/` e `crates/aimob-runtime/`. A instalação vazia passou pelo bootstrap e pelo fluxo integrado. O SQL de roles foi reduzido aos serviços usados; o loader SQL do Postgres inicializa também os papéis AIMOB. Nginx é a entrada pública desta composição, não há gateway Supabase adicional. O estado vigente consta na ADR 0040 e na evidência da reconstrução.

- Data: 2026-10-03.
- Base AIMOB: `main`, `b121901b8706c1d01017f8896440a023c5e77253`.
- Escopo: sugestão para instalação nova com dados novos. Não há obrigação de compatibilidade histórica neste piloto. Nenhum container foi executado, removido ou modificado por esta pesquisa.

## Snapshot

Usar o conjunto oficial `self-hosted/v0.8.2`, referência indicada no guia atual. URLs abaixo retornaram conteúdo na pesquisa; existência do manifesto da imagem, download no host e digest ainda devem ser verificados por `docker compose pull`/inspect na implementação. Não misturar tags escolhidas individualmente sem teste. [Guia Docker](https://supabase.com/docs/guides/self-hosting/docker).

| Serviço | Imagem declarada nesse snapshot |
| --- | --- |
| Banco | `supabase/postgres:17.6.1.136` |
| Auth | `supabase/gotrue:v2.196.0` |
| REST | `postgrest/postgrest:v14.17` |
| Storage | `supabase/storage-api:v1.74.0` |
| Gateway | `envoyproxy/envoy:v1.39.1` |

Fonte: [Compose pinado](https://raw.githubusercontent.com/supabase/supabase/self-hosted/v0.8.2/docker/docker-compose.yml). Para o perfil mínimo, copiar somente db/auth/rest/storage/api-gw. Retirar dependência do gateway em Studio, dependência Storage em imgproxy e transformação de imagem. Não incluir meta, Studio, Realtime, Edge Functions, Supavisor, logs ou funções adicionais. Esta redução é adaptação AIMOB a provar, não Compose oficial intacto.

Gateway: preservar configuração oficial ou reduzir explicitamente rotas/clusters a Auth e Storage, acrescentando somente rotas desejadas. O template completo contém referências a serviços removidos. O entrypoint oficial gera `lds.yaml` a partir de template e variáveis; não montar a saída como read-only. Sem Studio, não há necessidade de basic auth administrativa, mas autenticação das rotas e CORS precisam continuar coerentes. [Entry point](https://raw.githubusercontent.com/supabase/supabase/self-hosted/v0.8.2/docker/volumes/api/envoy/docker-entrypoint.sh), [rotas](https://raw.githubusercontent.com/supabase/supabase/self-hosted/v0.8.2/docker/volumes/api/envoy/lds.template.yaml), [clusters](https://raw.githubusercontent.com/supabase/supabase/self-hosted/v0.8.2/docker/volumes/api/envoy/cds.yaml).

## Inicialização PostgreSQL

Não reproduzir manualmente toda a base Supabase. A imagem incorpora migrations e inicialização dos schemas/roles. Seu Dockerfile define `POSTGRES_USER=supabase_admin` e `POSTGRES_DB=postgres`; preservar ambos no piloto. Montar somente arquivos complementares, evitando ocultar `/docker-entrypoint-initdb.d` com um bind de diretório inteiro. [Dockerfile PostgreSQL 17 atual](https://raw.githubusercontent.com/supabase/postgres/develop/Dockerfile-17), [protocolo de migrations](https://github.com/supabase/postgres/blob/develop/migrations/README.md). O Dockerfile em `develop` explica o mecanismo, mas não é prova do conteúdo exato da imagem pinada: verificar no runtime.

Complementos mínimos recomendados:

- [roles.sql](https://raw.githubusercontent.com/supabase/supabase/self-hosted/v0.8.2/docker/volumes/db/roles.sql) → `/docker-entrypoint-initdb.d/init-scripts/99-roles.sql`: atribui `POSTGRES_PASSWORD` a authenticator e administradores Auth/Storage, entre outros papéis incorporados.
- [jwt.sql](https://raw.githubusercontent.com/supabase/supabase/self-hosted/v0.8.2/docker/volumes/db/jwt.sql) → `/docker-entrypoint-initdb.d/init-scripts/99-jwt.sql`: fixa `app.settings.jwt_exp` usando `JWT_EXP`; não configura o segredo JWT.
- Script AIMOB posterior para schema de domínio, roles API/worker/migrador e PostGIS: separado dos schemas administrados por Auth/Storage.

O bootstrap possui papéis `anon`, `authenticated` e `service_role`; este último usa `BYPASSRLS`. Também concede privilégios default amplos em `public`. Consequentemente, manter domínio em schema dedicado, com grants explícitos e RLS, sem exposição em `PGRST_DB_SCHEMAS`. Evitar usar `service_role` como identidade SQL de API/worker. [Schema inicial oficial](https://raw.githubusercontent.com/supabase/postgres/develop/migrations/db/init-scripts/00000000000000-initial-schema.sql).

Configuração inicial sugerida, sem valores de segredo:

```dotenv
POSTGRES_DB=postgres
POSTGRES_HOST=db
POSTGRES_PORT=5432
JWT_EXPIRY=3600
PGRST_DB_SCHEMAS=public,storage
API_EXTERNAL_URL=http://localhost:8000/auth/v1
SUPABASE_PUBLIC_URL=http://localhost:8000
SITE_URL=http://localhost:5173
```

Auth utiliza conexão `supabase_auth_admin`; REST, `authenticator`; Storage, `supabase_storage_admin`. O banco recebe também `PGDATABASE`, `PGPORT`, `PGPASSWORD`, `POSTGRES_PASSWORD` e `JWT_EXP` conforme Compose. Gerar segredos aleatórios e chaves consistentes, nunca usar valores de exemplo. [Config referência pinada](https://raw.githubusercontent.com/supabase/supabase/self-hosted/v0.8.2/docker/CONFIG.md), [geração oficial](https://raw.githubusercontent.com/supabase/supabase/self-hosted/v0.8.2/docker/utils/generate-keys.sh).

## Auth e SMTP do piloto

Configuração copiável para Auth (URLs locais são proposta):

```yaml
GOTRUE_API_HOST: 0.0.0.0
GOTRUE_API_PORT: 9999
GOTRUE_DB_DRIVER: postgres
GOTRUE_JWT_ADMIN_ROLES: service_role
GOTRUE_JWT_AUD: authenticated
GOTRUE_JWT_DEFAULT_GROUP_NAME: authenticated
GOTRUE_EXTERNAL_EMAIL_ENABLED: "true"
GOTRUE_DISABLE_SIGNUP: "true"
GOTRUE_MAILER_AUTOCONFIRM: "false"
GOTRUE_SMTP_HOST: mailpit
GOTRUE_SMTP_PORT: 1025
GOTRUE_SMTP_ADMIN_EMAIL: aimob@example.test
GOTRUE_SMTP_SENDER_NAME: AIMOB local
GOTRUE_MAILER_URLPATHS_INVITE: /auth/v1/verify
GOTRUE_MAILER_URLPATHS_CONFIRMATION: /auth/v1/verify
GOTRUE_MAILER_URLPATHS_RECOVERY: /auth/v1/verify
```

Completar DB_DATABASE_URL, SITE_URL, URI_ALLOW_LIST, API_EXTERNAL_URL e JWT_SECRET/keys por ambiente. SMTP local não precisa usuário/senha. Mailpit é somente capturador de desenvolvimento; não entrega e-mail externo. Para conta de teste, criar via Admin API com e-mail confirmado; signup público permanece desabilitado. Auth aplica suas migrations ao iniciar. [Auth README da versão](https://raw.githubusercontent.com/supabase/auth/v2.196.0/README.md).

Provas HTTP, mantendo credenciais e tokens fora dos logs:

```http
GET /auth/v1/health
POST /auth/v1/admin/users
Authorization: Bearer <service-role-jwt>
apikey: <service-role-jwt>
Content-Type: application/json

{"email":"runtime@example.test","password":"<senha-gerada>","email_confirm":true}

POST /auth/v1/token?grant_type=password
apikey: <anon-jwt>
Content-Type: application/json

{"email":"runtime@example.test","password":"<senha-gerada>"}
```

Também testar refresh token e `GET /auth/v1/user`. No gateway, essas rotas precisam encaminhar `/auth/v1/` para `/` no serviço Auth. JWT emitido deve ter issuer/audience previstos; Rust deve validar assinatura, algoritmo, expiração e claims. Não interpretar este login de senha como prova do servidor OAuth/OIDC completo. [Rotas oficiais](https://raw.githubusercontent.com/supabase/supabase/self-hosted/v0.8.2/docker/volumes/api/envoy/lds.template.yaml).

## Storage e volumes Windows

Configuração sugerida:

```yaml
STORAGE_BACKEND: file
FILE_STORAGE_BACKEND_PATH: /var/lib/storage
GLOBAL_S3_BUCKET: aimob-local
TENANT_ID: aimob-local
REGION: local
ENABLE_IMAGE_TRANSFORMATION: "false"
POSTGREST_URL: http://rest:3000
```

Completar DATABASE_URL e JWT/key config coerentes com Auth/REST. Criar bucket privado e testar upload, download e SHA-256 dos mesmos bytes; persistir metadados e bytes em volumes distintos. [Config Storage](https://supabase.com/docs/guides/self-hosting/storage/config).

No Windows/Docker Desktop em Linux containers, preferir volumes nomeados para PostgreSQL data, `/etc/postgresql-custom` e Storage; usar bind read-only somente para SQL e configuração. Esses volumes são geridos pelo Docker, evitando permissões e semântica de caminhos NTFS para os dados. [Docker volumes](https://docs.docker.com/engine/storage/volumes/), [Docker Desktop WSL](https://docs.docker.com/desktop/features/wsl/).

```yaml
volumes:
  aimob-supabase-data:
  aimob-supabase-config:
  aimob-supabase-storage:
```

Remover sufixos SELinux `:z/:Z` no Windows; manter scripts `.sh` com LF e UTF-8 sem BOM. O guia documenta falhas de entrypoint com CRLF. Nos binds usar sintaxe longa, caminhos relativos ao Compose e `create_host_path: false` para não transformar arquivo inexistente em diretório. O named volume inicial em `/etc/postgresql-custom` recebe conteúdo inicial da imagem; não usar `nocopy`. [Guia Supabase Windows/CRLF](https://supabase.com/docs/guides/self-hosting/docker), [semântica volumes](https://docs.docker.com/engine/storage/volumes/).

Publicar gateway e SMTP UI apenas em `127.0.0.1` no piloto. PostgreSQL pode ficar interno para Rust em container; se Rust roda no host, mapear uma porta localhost dedicada após verificar conflito, mantendo o número interno 5432. Não usar `localhost` dentro dos serviços para alcançar outro container.

## Aceite mínimo do runtime

1. Pull das imagens e captura de digests; `docker compose config` sem segredos no output compartilhado.
2. Banco ready, extensão PostGIS real e roles/grants verificados; Auth e Storage migrations concluídas.
3. Criar usuário, autenticar, refrescar e consultar usuário usando rotas externas.
4. Bucket privado: roundtrip bytes/hashes, rejeição anônima e acesso autorizado.
5. Reiniciar serviços sem remover volumes e comprovar persistência.
6. Rust acessa banco sob role restrita, tenant RLS provado; Gotenberg/veraPDF são gates próprios.

Os comandos e configurações desta nota são propostas de implementação. Nenhum resultado de runtime foi declarado como executado.

## Auxiliar veraPDF real

O workflow oficial versionado publica `verapdf/cli:v1.28.2`, com o prefixo `v`, usando instalador 1.28.2. A tag é demonstrada pela configuração de publicação; consulta direta ao registry ficou indisponível nesta pesquisa, portanto o pull e digest devem ser comprovados no host. [Workflow oficial no tag](https://raw.githubusercontent.com/veraPDF/veraPDF-apps/v1.28.2/.github/workflows/push-dockerhub.yml).

O [Dockerfile oficial](https://raw.githubusercontent.com/veraPDF/veraPDF-apps/v1.28.2/Dockerfile) define aplicativo `/opt/verapdf`, entrypoint `/opt/verapdf/verapdf`, JRE `/opt/java/openjdk`, base Alpine e usuário sem privilégio. Duas integrações possíveis:

- Binário worker Rust estático musl sobre `FROM verapdf/cli:v1.28.2`, substituindo somente entrypoint por worker; CLI continua disponível por subprocesso.
- Copiar `/opt/verapdf` para imagem Debian do worker e instalar JRE Debian compatível, conservando licenças e versionamento. Não copiar o JRE Alpine/musl diretamente para base glibc.

Não criar sidecar HTTP do validador sem necessidade. Rodar CLI real no worker documental:

```text
/opt/verapdf/verapdf --flavour 2b --format xml /workspace/candidate.pdf
```

Preservar XML bruto, hash do PDF, versão da ferramenta e perfil. Exigir `isCompliant=true`, exatamente um job e nenhuma falha de parsing, criptografia, memória ou exceção; exit code isolado não prova conformidade. Testar um PDF/A válido e um negativo real. [Documentação CLI](https://docs.verapdf.org/cli/validation/).
