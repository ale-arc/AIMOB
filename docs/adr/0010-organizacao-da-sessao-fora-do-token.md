# ADR 0010: organização da sessão fora do token

- Status: Accepted
- Data: 2026-08-13
- Escopo: superfície de autenticação da API (`apps/api/src/auth/`), realm do Keycloak (`infra/keycloak/aimob-realm.json`)

## Contexto

Uma pessoa tem uma credencial e N vínculos: o mesmo usuário pode ser membro de várias organizações, com um papel em cada ([#154](https://github.com/ale-arc/aimob-privado/issues/154)). Até aqui a organização vinha assinada no token, num claim `organization_id` produzido por um client scope do realm, e o verifier recusava token sem ele. Um token carrega uma organização só, e trocar de organização exigiria nova autorização — o que fecha a porta ao vínculo múltiplo.

O dossiê [`docs/research/2026-08-13-keycloak-organizacao-por-sessao.md`](../research/2026-08-13-keycloak-organizacao-por-sessao.md) levantou quatro caminhos contra as fontes primárias do Keycloak 26.6 e do oidc-client-ts ([#166](https://github.com/ale-arc/aimob-privado/issues/166)):

1. **Recurso Organizations nativo** com scope `organization:<alias>`. Cobre o caso, mas espelha organizações no Keycloak (passam a existir em dois lugares), muda o browser flow para identity-first, e a troca silenciosa exige `signinSilent({forceIframeAuth})` — upgrade do oidc-client-ts e IdP no mesmo site que o app, sob pena de bloqueio de cookie de terceiros.
2. **Protocol mapper custom** lendo session note: reimplementa o mapper nativo com SPI própria dentro do container. Custo alto, ganho nenhum.
3. **Token exchange V2**: vedado a public clients pela documentação oficial; a SPA não pode usá-lo.
4. **Seleção fora do token**: a organização viaja num header por requisição e é validada contra `role_assignments`.

## Decisão

Adotamos a forma 4 ([#167](https://github.com/ale-arc/aimob-privado/issues/167), implementada em [#183](https://github.com/ale-arc/aimob-privado/issues/183)). O token prova **identidade**: credencial (`sub`) e papéis reivindicados. A **organização da sessão** viaja no header `x-selected-organization` e só vale depois de conferida contra os vínculos no banco.

O fundamento é que a fronteira de segurança real não muda. O claim assinado nunca autorizou nada sozinho: o resolver sempre o re-validou contra `role_assignments` antes de qualquer acesso, e o RLS só enxerga o que o banco aprovou. O que sai é uma redundância, não uma checagem.

Decorre daí:

1. Contrato de três ramos: header ausente com um vínculo entra direto; ausente com N devolve `409 ORGANIZATION_SELECTION_REQUIRED` com a lista de vínculos; presente sem vínculo devolve 403, mesmo com token válido.
2. A contagem que decide entre entrar e perguntar é sobre os vínculos **como o banco os conhece**. Nenhum vínculo é escondido do seletor por causa do que o token carrega; o cruzamento com os papéis reivindicados acontece só na organização escolhida, e sua falta tem recusa própria.
3. O client scope `organization` do realm e a variável `OIDC_ORGANIZATION_CLAIM` deixam de existir. O atributo `organization_id` no user profile do Keycloak não é declarado.
4. Ler vínculos acontece **antes** de haver organização de sessão, então o RLS de `role_assignments` (que pressupõe a escolha feita) não serve. A leitura sai pela função `session_organization_memberships` (migração 052), `SECURITY DEFINER`, `REVOKE ALL ... FROM PUBLIC` e `GRANT EXECUTE` só a `aimob_api` — a mesma forma que `public_report_verification` já usa. A função devolve apenas os vínculos da credencial pedida.

## Consequências

- Troca de organização não passa pelo IdP: sem iframe `prompt=none`, sem dependência de cookie same-site, sem upgrade do oidc-client-ts.
- O provisionamento fica mais simples: organização existe só no banco, e o Keycloak cuida de credencial e papéis.
- **A organização deixa de ser assinada pelo IdP.** Um token roubado passa a valer para todas as organizações da pessoa, não só a escolhida — mitigação parcial, já que quem rouba o token de hoje rouba junto a organização nele.
- **Um consumidor futuro do token que não alcance o banco não deriva a organização sozinho.** Qualquer serviço ou gateway nessa posição precisa consultar o banco ou motivar a volta à forma 1.
- **A organização efetiva precisa ir para log e auditoria por requisição**: o token sozinho não a nomeia mais. A API ainda não tem costura de log por requisição; quando tiver, a organização da sessão entra nela. Registrado aqui para não se perder.
- **Realm e API viram juntos.** Remover o client scope e parar de exigir o claim são a mesma mudança: um realm que ainda emite o claim é inofensivo (ninguém o lê), mas uma API que ainda o exigisse recusaria todo token de um realm já atualizado. A ordem segura é API primeiro.
- A migração para a forma 1 continua aditiva: alias = UUID da organização, o claim volta ao token e o verifier volta a conferi-lo **sem tocar no resolver nem no RLS** — os dois desenhos terminam na mesma fronteira, o banco.
