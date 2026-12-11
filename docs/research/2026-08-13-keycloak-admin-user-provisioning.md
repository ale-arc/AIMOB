# Pesquisa: criação e convite de usuários via Keycloak Admin API

- **Ticket:** [#147](https://github.com/ale-arc/aimob-privado/issues/147) (parte de #143)
- **Data:** 2026-08-13
- **Versão de referência:** Keycloak 26 (o `compose.yaml` usa `quay.io/keycloak/keycloak:26.6.3`, perfil `identity`)
- **Fontes primárias:** OpenAPI oficial da Admin REST API ([`docs-api/latest/rest-api/openapi.json`](https://www.keycloak.org/docs-api/latest/rest-api/openapi.json)), [Server Administration Guide](https://www.keycloak.org/docs/latest/server_admin/index.html), [guia de import/export](https://www.keycloak.org/server/importExport), código-fonte do Keycloak no branch `release/26.4`, e os arquivos locais `infra/keycloak/aimob-realm.json`, `compose.yaml`, `apps/api/src/auth/oidc-tenant.resolver.ts` e `infra/database/migrations/001_foundation.sql`.

---

## 1. Criar usuário via Admin REST API

### Endpoint e payload

`POST /admin/realms/{realm}/users` — "Create a new user. Username must be unique." Respostas: `201 Created`, `400`, `403`, `409 Conflict` (username/e-mail duplicado), `500`. O corpo é uma `UserRepresentation`; campos relevantes para provisionamento: `username`, `email`, `firstName`, `lastName`, `enabled`, `emailVerified`, `attributes`, `credentials` (lista de `CredentialRepresentation`), `requiredActions`, `realmRoles`, `groups`.
Fonte: OpenAPI oficial (`paths./admin/realms/{realm}/users.post` e `components.schemas.UserRepresentation`).

Exemplo mínimo para o realm `aimob`:

```http
POST /admin/realms/aimob/users
Authorization: Bearer <token do service account>
Content-Type: application/json

{
  "username": "maria.silva",
  "email": "maria.silva@example.com",
  "firstName": "Maria",
  "lastName": "Silva",
  "enabled": true,
  "emailVerified": false,
  "requiredActions": ["UPDATE_PASSWORD", "VERIFY_EMAIL"],
  "attributes": { "organization_id": ["<uuid-da-organização>"] }
}
```

> **Atenção (unmanaged attributes):** desde o Keycloak 24, atributos não declarados no *User Profile* do realm são **ignorados silenciosamente** pela Admin API — a política padrão de "Unmanaged attributes" é `Disabled`. Como o claim `organization_id` do token vem de um atributo de usuário (mapper `oidc-usermodel-attribute-mapper` no scope `organization` do `aimob-realm.json`), o realm precisa declarar `organization_id` no user profile **ou** mudar a política para `Enabled`/`Admin can edit`; caso contrário o `attributes.organization_id` do payload acima é descartado na criação.
> Fontes: [server_admin/user-profile.adoc](https://github.com/keycloak/keycloak/blob/main/docs/documentation/server_admin/topics/users/user-profile.adoc) ("unmanaged attributes are disabled by default"); [keycloak/keycloak#25984](https://github.com/keycloak/keycloak/issues/25984) (criação via Admin API com atributo arbitrário: "the attribute would be ignored").

### Papéis de realm (administrator/evaluator/reviewer)

`realmRoles` dentro da `UserRepresentation` existe, mas o caminho garantido é o endpoint dedicado após a criação:
`POST /admin/realms/{realm}/users/{user-id}/role-mappings/realm` — "Add realm-level role mappings to the user"; corpo: array de `RoleRepresentation` (`id` + `name`). Resposta `204`.
Fonte: OpenAPI oficial (`paths./admin/realms/{realm}/users/{user-id}/role-mappings/realm.post`).

### Autenticação da chamada (service account / client credentials)

- "Each client has a built-in service account which allows it to obtain an access token" — um client **confidencial** com service account habilitado (`serviceAccountsEnabled: true`) obtém token pelo grant `client_credentials` no endpoint `POST /realms/{realm}/protocol/openid-connect/token`. "Client Credentials are used when clients (applications and services) want to obtain access on behalf of themselves rather than on behalf of a user."
  Fontes: [Server Administration Guide — Service accounts](https://www.keycloak.org/docs/latest/server_admin/index.html); [Securing Applications — OIDC layers](https://www.keycloak.org/securing-apps/oidc-layers).
- Para gerenciar usuários do próprio realm, o service account precisa de **client roles do client interno `realm-management`** desse realm: no mínimo `manage-users` (criar/atualizar/deletar usuários, resetar senha, disparar e-mails de ação) e `view-users`/`query-users` para leitura.
  Fonte: [Server Administration Guide — Admin console access control](https://www.keycloak.org/docs/latest/server_admin/index.html) (roles `manage-users`, `view-users` do client `realm-management`).
- Recomendação para o AIMOB: criar um client dedicado (ex.: `aimob-provisioner`) no realm `aimob`, confidencial, com `serviceAccountsEnabled: true`, `standardFlowEnabled: false`, e mapear no service account apenas `manage-users` (+ `view-users`). Evitar usar o admin bootstrap do realm `master` (`KC_BOOTSTRAP_ADMIN_*` no `compose.yaml`) em runtime — é credencial humana de bootstrap, não de serviço.

## 2. Fluxo de convite (e-mail de definição de conta)

### Required actions

"Required actions are actions a user must perform during the authentication process. A user will not be able to complete the authentication process until these actions are complete."

- `UPDATE_PASSWORD` — força o usuário a definir/trocar a senha.
- `VERIFY_EMAIL` — exige verificação do e-mail; "when enabled at the realm level, the VERIFY_EMAIL required action will be automatically added to the user account" (flag `verifyEmail` do realm).

Fonte: [Server Administration Guide — Required actions](https://www.keycloak.org/docs/latest/server_admin/index.html).

### `execute-actions-email`

`PUT /admin/realms/{realm}/users/{user-id}/execute-actions-email` — "Send an email to the user with a link they can click to execute particular actions." Query params opcionais: `client_id`, `redirect_uri` ("Redirect uri must be a valid uri for the particular clientId"; sem redirect, não há link de retorno após concluir), `lifespan` ("Number of seconds after which the generated token expires"). Corpo: **array JSON de strings** com as ações (ex.: `["UPDATE_PASSWORD","VERIFY_EMAIL"]`). Resposta `204 No Content`.
Fonte: OpenAPI oficial (`paths./.../execute-actions-email.put`).

Nuance de implementação: as ações do corpo viajam **dentro do action token do link**; são independentes do campo `requiredActions` gravado no usuário. Definir `requiredActions` na criação **e** enviar o e-mail é a combinação robusta — se o link expirar, o usuário ainda é forçado a cumprir as ações no primeiro login (via "Esqueci a senha" ou senha temporária).

Há também `PUT /admin/realms/{realm}/users/{user-id}/send-verify-email` (só verificação de e-mail): "The default for the redirect is the account client. The default for the lifespan is 12 hours."
Fonte: OpenAPI oficial (`paths./.../send-verify-email.put`).

### Expiração do link

- O padrão para ações iniciadas por admin é o **"Default Admin-Initiated Action Lifespan" = 12 horas** (campo `actionTokenGeneratedByAdminLifespan` da `RealmRepresentation`, em segundos; 43200). O parâmetro `lifespan` da chamada sobrepõe o padrão por e-mail enviado.
  Fontes: OpenAPI (`send-verify-email`: "The default for the lifespan is 12 hours"; `RealmRepresentation.actionTokenGeneratedByAdminLifespan`); [keycloak/keycloak#32547](https://github.com/keycloak/keycloak/issues/32547) (confirma o padrão de 12h e que o valor via API é respeitado).
- Ações iniciadas pelo usuário (ex.: "esqueci a senha") usam `actionTokenGeneratedByUserLifespan` (padrão 5 minutos), que não é o caso do convite.

### Dependência de SMTP

O envio exige SMTP configurado no realm: "To enable Keycloak to send emails, you provide Keycloak with your SMTP server settings", e "Specify Host and From in the Email tab in order for Keycloak to be able to send the reset email" — `Host` e `From` são obrigatórios. Sem isso, `execute-actions-email`/`send-verify-email` falham com `500`. Na `RealmRepresentation` de import, o bloco é `smtpServer` (mapa string→string: `host`, `port`, `from`, `auth`, `user`, `password`, `starttls`, `ssl`...).
Fontes: [Server Administration Guide — Email settings](https://www.keycloak.org/docs/latest/server_admin/index.html); OpenAPI (`RealmRepresentation.smtpServer`).

## 3. Senha temporária vs. e-mail de definição de senha

**Opção A — senha temporária definida pelo admin:**
`PUT /admin/realms/{realm}/users/{user-id}/reset-password` com `CredentialRepresentation` `{"type":"password","value":"<senha>","temporary":true}` (resposta `204`). Com `temporary: true`, o Keycloak adiciona a exigência de troca no próximo login. Alternativa: embutir `credentials` no próprio `POST /users`.
Fonte: OpenAPI (`paths./.../reset-password.put`, `components.schemas.CredentialRepresentation`: campos `type`, `value`, `temporary`).

**Opção B — e-mail `execute-actions-email` com `UPDATE_PASSWORD` (+ `VERIFY_EMAIL`):** o usuário define a própria senha pelo link.

| Critério | A: senha temporária | B: e-mail de definição |
|---|---|---|
| SMTP no realm | não exige | **exige** (`smtpServer`) |
| Segredo transita fora do Keycloak | sim — a senha temporária precisa ser comunicada por canal próprio (admin vê/transmite o segredo) | não — só o link; a senha nunca passa pelo admin |
| Verificação de e-mail | separada (exige `VERIFY_EMAIL` + SMTP do mesmo jeito, se desejada) | integrada (mesmo link executa `VERIFY_EMAIL`) |
| Expiração | a senha temporária não expira sozinha (fica válida até o primeiro login) | link expira (12h padrão; configurável por chamada via `lifespan`) |
| Falhas operacionais | nenhuma dependência de e-mail | e-mail pode não chegar; precisa de "reenviar convite" (nova chamada `execute-actions-email`) |
| Auditoria/UX institucional | fraca (senha por WhatsApp/planilha é anti-padrão) | forte — fluxo de convite padrão de mercado |

**Recomendação:** B como fluxo principal (convite por e-mail com `UPDATE_PASSWORD` + `VERIFY_EMAIL`, `lifespan` explícito e endpoint de reenvio), com A disponível apenas como contingência administrativa (ambiente sem SMTP, ex.: dev local).

## 4. O que o `aimob-realm.json` atual tem — e o que falta

### Já configurado (`infra/keycloak/aimob-realm.json`)

- Realm `aimob`, `enabled`, `registrationAllowed: false` (sem auto-registro — coerente com provisionamento institucional), `loginWithEmailAllowed: true`.
- Realm roles `administrator`, `evaluator`, `reviewer` — os mesmos nomes que `apps/api/src/auth/oidc-tenant.resolver.ts` espera (`oidcRolePrecedence`).
- Um único client: `aimob-web`, **público**, standard flow + PKCE S256, sem service account.
- Client scope `organization` com mapper `oidc-usermodel-attribute-mapper` lendo o **atributo de usuário** `organization_id` para o claim `organization_id` (ID e access token).

### Faltando para o provisionamento

1. **Client de serviço:** não há client confidencial com `serviceAccountsEnabled: true` nem mapeamento de roles `realm-management` (`manage-users`, `view-users`). No import JSON, o vínculo de roles do service account pode ser declarado com uma entrada em `users` com `serviceAccountClientId` e `clientRoles: {"realm-management": [...]}`.
2. **SMTP:** não há bloco `smtpServer` — `execute-actions-email` falharia hoje com 500. Em dev, apontar para um MailHog/Mailpit no compose.
3. **User profile / unmanaged attributes:** o realm não declara `organization_id` no user profile nem define `unmanagedAttributePolicy`; com o padrão (`Disabled`), o atributo enviado pela Admin API é **ignorado** e o claim `organization_id` sai vazio — quebrando o `auth-token.verifier.ts`, que rejeita token sem `organization_id`. É o gap mais traiçoeiro.
4. **Required actions / verifyEmail:** as ações built-in (`UPDATE_PASSWORD`, `VERIFY_EMAIL`) existem por padrão em realm novo, então nada é estritamente necessário; opcionalmente fixar `verifyEmail: true` no realm para adicionar `VERIFY_EMAIL` automaticamente a toda conta.
5. **Lifespan:** sem override de `actionTokenGeneratedByAdminLifespan` (fica o padrão de 12h — provavelmente adequado; para convites mais longos, usar o query param `lifespan`).
6. **Operacional:** `start --import-realm` (usado no `compose.yaml`) só importa na primeira vez — "If a realm already exists in the server, the import operation is skipped". Mudanças no JSON exigem recriar o volume/realm ou aplicar via Admin API.
   Fonte: [guia de import/export](https://www.keycloak.org/server/importExport).

## 5. `sub` (oidc_subject) é conhecido na criação? Vínculo antecipado vs. primeiro login

**Sim, é conhecido.** Dois fatos de fonte primária:

1. `POST /admin/realms/{realm}/users` responde `201` com header `Location` terminando no **id do usuário criado**. Código-fonte (branch `release/26.4`, [`UsersResource.java`](https://github.com/keycloak/keycloak/blob/release/26.4/services/src/main/java/org/keycloak/services/resources/admin/UsersResource.java)):
   ```java
   return Response.created(session.getContext().getUri().getAbsolutePathBuilder().path(user.getId()).build()).build();
   ```
2. O claim `sub` dos tokens é exatamente esse id. Código-fonte ([`SubMapper.java`](https://github.com/keycloak/keycloak/blob/release/26.4/services/src/main/java/org/keycloak/protocol/oidc/mappers/SubMapper.java), mapper padrão "Subject (sub)"):
   ```java
   token.subject(userSession.getUser().getId());
   ```

Logo, `sub` = UUID do usuário Keycloak, disponível no instante da criação via `Location` (basta extrair o último segmento do path).

**Consequência para o AIMOB:** o vínculo **deve ser antecipado** — não é só viável, é exigido pela arquitetura atual. O `PostgresOidcTenantResolver` (`apps/api/src/auth/oidc-tenant.resolver.ts`) **não cria** usuário no primeiro login: ele faz `SELECT ... FROM users JOIN role_assignments ... WHERE users.oidc_subject=$1` e lança `UnauthorizedException` se não houver linha + role. Sem a linha em `users` (com `oidc_subject` preenchido — `NOT NULL UNIQUE` em `001_foundation.sql`) e a `role_assignments` correspondente, o usuário convidado nunca autentica na API. O fluxo de provisionamento fica, transacionalmente:

1. `POST /admin/realms/aimob/users` → extrai `{user-id}` do `Location`;
2. `POST .../users/{user-id}/role-mappings/realm` (role realm);
3. `INSERT INTO users (oidc_subject, display_name, email)` + `INSERT INTO role_assignments`;
4. `PUT .../users/{user-id}/execute-actions-email?lifespan=...` com `["UPDATE_PASSWORD","VERIFY_EMAIL"]`.

Com compensação (deletar/desabilitar o usuário no Keycloak) se o passo 3 falhar — Keycloak e Postgres não compartilham transação.

---

## Resumo executivo

1. Criação: `POST /admin/realms/{realm}/users` (`201` + id no `Location`); roles de realm via `POST .../role-mappings/realm`; chamada autenticada por client confidencial com service account e roles `manage-users`/`view-users` do client `realm-management` do realm.
2. Convite: `PUT .../execute-actions-email` com corpo `["UPDATE_PASSWORD","VERIFY_EMAIL"]`; expiração padrão 12h (`actionTokenGeneratedByAdminLifespan`), sobreponível por `lifespan`; exige `smtpServer` no realm.
3. Senha temporária (`reset-password`, `temporary: true`) funciona sem SMTP, mas transita segredo fora do Keycloak; o convite por e-mail é o fluxo recomendado.
4. O `aimob-realm.json` cobre roles, client web e o mapper `organization_id`, mas falta: client de serviço, SMTP, e — crítico — user profile declarando `organization_id` (senão a Admin API ignora o atributo).
5. O `sub` é o UUID do usuário Keycloak, conhecido na criação — o vínculo em `users`/`role_assignments` deve ser feito antecipadamente, pois o resolver atual rejeita login de quem não tem linha e role no Postgres.
