# Pesquisa: tematizar a tela de login do Keycloak com a marca AIMOB

- **Data:** 2026-08-13
- **Ticket:** [#148](https://github.com/ale-arc/aimob-privado/issues/148) (parte de #143)
- **Pergunta:** como aplicar a identidade visual do AIMOB (IBM Plex, estilo dos cards do SPA) à página de login do Keycloak 26 rodando no container do `compose.yaml`?
- **Fontes primárias:** guia oficial de temas do Keycloak ([keycloak.org/ui-customization/themes](https://www.keycloak.org/ui-customization/themes)), guia de containers ([keycloak.org/server/containers](https://www.keycloak.org/server/containers)), guia de import/export ([keycloak.org/server/importExport](https://www.keycloak.org/server/importExport)), código-fonte do Keycloak na tag `26.6.3` (mesma versão do `compose.yaml`), e docs do Keycloakify ([docs.keycloakify.dev](https://docs.keycloakify.dev/)).

## TL;DR

Um login theme "child" chamado `aimob` com `parent=keycloak.v2` — **dois arquivos**: um `theme.properties` e um CSS — cobre logo, cores e fonte sem forkar nenhum template FreeMarker. Monta-se por bind mount em `/opt/keycloak/themes/aimob` (nenhum `kc.sh build` necessário para temas em diretório) e fixa-se no realm com `"loginTheme": "aimob"` no `aimob-realm.json`. Keycloakify é overkill para esse escopo. O que exige fork de template: mudar a estrutura HTML da página (novos elementos, layout de duas colunas etc.).

## 1. Mecanismo de temas do Keycloak 26

### Onde os temas vivem

Duas formas de instalar ([guia de temas](https://www.keycloak.org/ui-customization/themes)):

1. **Diretório**: copiar a pasta do tema para o diretório `themes/` da distribuição do servidor (`/opt/keycloak/themes` no container). O diretório vem vazio por padrão (só um README sobre os temas default).
2. **JAR**: empacotar como arquivo com `META-INF/keycloak-themes.json` e colocar em `providers/`.

Estrutura mínima de um login theme em diretório:

```
themes/aimob/
└── login/
    ├── theme.properties
    └── resources/
        ├── css/aimob.css
        ├── img/logo-aimob.svg
        └── fonts/ibm-plex-sans-*.woff2
```

### theme.properties — chaves relevantes

Do guia oficial de temas:

| Chave | Efeito |
|---|---|
| `parent` | "Parent theme to extend" — herda templates, mensagens e recursos |
| `import` | "Import resources from another theme" |
| `styles` | "Space-separated list of styles to include" |
| `stylesCommon` | Lista de estilos "common" (vendor, PatternFly) |
| `locales` | Lista de locales suportados |
| `darkMode` | Liga/desliga dark mode (o `keycloak.v2` traz `darkMode=true`) |

### Herança: `base` vs `keycloak.v2`

- **`base`**: só "a message bundle" — sem HTML nem CSS; extender `base` significa escrever tudo.
- **`keycloak.v2`**: o login theme default do Keycloak 26. Seu `theme.properties` real ([tag 26.6.3](https://raw.githubusercontent.com/keycloak/keycloak/26.6.3/themes/src/main/resources/theme/keycloak.v2/login/theme.properties)) declara `parent=base`, `import=common/keycloak`, `darkMode=true`, `styles=css/styles.css` e `stylesCommon` apontando para PatternFly v5 (`patternfly.min.css`, `patternfly-addons.css`). Todo o mapeamento de classes de formulário/botões é PatternFly v5 (`pf-v5-c-*`).

A resolução de recursos é hierárquica: o que o tema filho não define é buscado no pai. Templates são sobrescritos por caminho idêntico (copiar `login.ftl` para o tema filho substitui o do pai) — e o guia avisa: "when upgrading to a new release" pode ser preciso "update your custom templates".

### O mínimo para logo, cores e fonte (sem fork de template)

`themes/aimob/login/theme.properties`:

```properties
parent=keycloak.v2
styles=css/styles.css css/aimob.css
darkMode=false
```

Pontos que a documentação confirma:

- As chaves do `theme.properties` do filho **substituem** as do pai (não são mescladas): para manter o CSS do `keycloak.v2` é preciso re-listar `css/styles.css` antes do nosso. "To override styles from the parent stylesheets, ensure that your stylesheet is listed last."
- `css/styles.css` não existe no tema filho, então resolve para o do pai; `css/aimob.css` vem do nosso `resources/`.
- `darkMode=false` evita ter que estilizar dois esquemas de cor (o SPA AIMOB é `color-scheme: light` em `apps/web/src/styles.css`).

**Logo**: o `template.ftl` do `keycloak.v2` (tag 26.6.3) renderiza a marca assim:

```html
<header id="kc-header" class="pf-v5-c-login__header">
  <div id="kc-header-wrapper" class="pf-v5-c-brand">
    ${kcSanitize(msg("loginTitleHtml",(realm.displayNameHtml!'')))?no_esc}
  </div>
</header>
```

Ou seja, há dois ganchos sem fork: (a) `displayNameHtml` do realm aceita HTML sanitizado (pode carregar um `<img>`/`<span>` de marca), e (b) CSS no `#kc-header-wrapper` (esconder o texto e aplicar `background-image` com o logo do `resources/img/`). O `aimob-realm.json` atual só define `displayName: "AIMOB"`.

**Fonte (IBM Plex)**: a página de login é servida pelo Keycloak, não pelo SPA — a fonte precisa ser embarcada no tema (`resources/fonts/*.woff2` + `@font-face` no `aimob.css`) ou carregada de CDN. Embarcar é o caminho robusto (funciona offline e não depende dos headers de Security Defenses do realm).

**Cores**: replicar os tokens do SPA (`--graphite-950: #102129`, `--blueprint-600: #087d92`, `--paper: #f8faf9`, `--canvas: #edf2f2`, `--line: #d9e2e3`, `--ink: #1b2b33`, `--muted: #61727a`, sombra `0 16px 40px rgba(18,42,52,.09)`, radius 6–10px — ver `apps/web/src/styles.css`) sobrescrevendo as variáveis/classes PatternFly v5 no `aimob.css`.

## 2. Montagem no container do `compose.yaml`

O serviço `identity` roda `quay.io/keycloak/keycloak:26.6.3` com `kc.sh start --import-realm` e já monta o realm por bind mount. O tema entra do mesmo jeito:

```yaml
volumes:
  - ./infra/keycloak/aimob-realm.json:/opt/keycloak/data/import/aimob-realm.json:ro
  - ./infra/keycloak/themes/aimob:/opt/keycloak/themes/aimob:ro   # novo
```

- **Temas em diretório não exigem `kc.sh build`** — o passo de build/augmentação descrito no [guia de containers](https://www.keycloak.org/server/containers) (Dockerfile com `ADD ... /opt/keycloak/providers/` + `RUN /opt/keycloak/bin/kc.sh build` + `start --optimized`) é o fluxo para **providers JAR**. Imagem derivada só se torna necessária se o tema for empacotado como JAR ou quando se quiser imagem imutável para produção.
- O compose atual usa `start` **sem** `--optimized`, então o servidor faz a augmentação sozinho no startup — nada quebra ao adicionar o mount. Se um dia o serviço migrar para `--optimized`, o build passa a ser responsabilidade da imagem (Dockerfile derivado), e aí vale copiar o tema para dentro da imagem em vez de bind mount.
- **Cache de temas em dev**: com `start`, o cache fica ligado. Para editar CSS sem reiniciar o container, o guia de temas indica:

  ```
  bin/kc.sh start --spi-theme--static-max-age=-1 --spi-theme--cache-themes=false --spi-theme--cache-templates=false
  ```

  Isso "makes it possible to edit theme resources directly from the `themes` directory without restarting Keycloak". Conteúdo gzip cacheado fica em `data/tmp/kc-gzip-cache` (apagar se necessário). O guia adverte: "Be sure to re-enable caching in production as it will significantly impact performance." Sugestão prática: deixar essas flags só num override de dev (`compose.dev.yaml`), não no `compose.yaml`.

## 3. Keycloakify: vale a pena aqui?

O que é ([docs.keycloakify.dev](https://docs.keycloakify.dev/)): ferramenta que gera temas de login/account/email a partir de **React/Angular/Svelte** (React recomendado), com starter em Vite e Storybook para testar componentes isolados; o build (`npm run build-keycloak-theme`) "bundles your theme into a JAR file, ready to import directly into Keycloak", que vai para `/opt/keycloak/providers`. Compatibilidade declarada com Keycloak desde a v11.

| | Tema FreeMarker child (`parent=keycloak.v2`) | Keycloakify |
|---|---|---|
| Escopo logo/cores/fonte | 2 arquivos (properties + CSS) | Projeto npm inteiro (Vite, Storybook, build de JAR) |
| Pipeline | Nenhum build; bind mount direto | Build de JAR a cada mudança + deploy em `providers/` |
| DX | Editar CSS cru sobre classes PatternFly | TypeScript/React, hot reload, Storybook |
| Risco de upgrade do Keycloak | CSS acoplado ao markup PF v5 do `keycloak.v2` | Keycloakify absorve mudanças de template entre versões |
| Redesenho profundo do HTML | Exige fork de `.ftl` | Ponto forte: componentes React próprios |

**Veredito para o AIMOB**: overkill. O SPA não usa biblioteca de UI nem React no fluxo de login (o login é redirect para o Keycloak), e o objetivo é só marca (logo + cores + IBM Plex). Introduzir um segundo projeto frontend com build de JAR para isso custa mais do que o tema child de 2 arquivos. Keycloakify passa a valer se um dia o requisito virar "página de login com layout próprio/campos customizados" — o mesmo cenário que exigiria fork de templates.

## 4. Fixar o tema no realm (`infra/keycloak/aimob-realm.json`)

O campo é `loginTheme`, confirmado na `RealmRepresentation` do código-fonte 26.6.3 (`protected String loginTheme;`, ao lado de `accountTheme`, `adminTheme`, `emailTheme`):

```json
{
  "realm": "aimob",
  "displayName": "AIMOB",
  "loginTheme": "aimob"
}
```

**Caveat de import** ([guia de import/export](https://www.keycloak.org/server/importExport)): com `--import-realm`, "If a realm already exists in the server, the import operation is skipped". No compose atual o serviço `identity` **não tem volume persistente** para `/opt/keycloak/data`, então cada recriação do container parte de banco vazio e re-importa o realm — o `loginTheme` novo pega. Se algum ambiente ganhar storage persistente, o campo terá que ser aplicado por admin console/`kcadm` ou pelo comando dedicado `import` (que sobrescreve), não pelo `--import-realm` do startup.

## 5. Limitações sem fork de templates FreeMarker

O que **dá** sem fork:

- Todo o visual via CSS (cores, fonte, radius, sombras, fundo da página, card de login) — sobrescrevendo classes PatternFly v5.
- Logo via `displayNameHtml` do realm e/ou CSS em `#kc-header-wrapper`.
- Textos: message bundles (`login/messages/messages_pt_BR.properties` no tema filho sobrescreve chaves individuais do pai, ex.: `loginTitleHtml`).
- Dark mode on/off (`darkMode=` no properties).

O que **não dá** confortavelmente:

1. **Estrutura HTML**: adicionar elementos (rodapé com links, painel lateral ilustrado, layout duas-colunas estilo `auth-shell`), reordenar campos ou mudar o wrapper do card exige copiar/forkar `template.ftl`/`login.ftl` — e o guia oficial avisa que templates forkados podem precisar de atualização a cada release do Keycloak.
2. **Acoplamento ao PatternFly v5**: o CSS custom mira classes internas (`pf-v5-c-login__*`, `pf-v5-c-brand`, mapeadas no `theme.properties` do `keycloak.v2`). Uma major do Keycloak que troque a versão do PatternFly quebra silenciosamente o CSS — é manutenção contínua, ainda que muito menor que manter fork de `.ftl`.
3. **Réplica pixel-perfect do SPA**: classes como `content-card`/`auth-shell` do `styles.css` não são reutilizáveis diretamente (a página é renderizada pelo Keycloak); o tema replica os *tokens* (cores/fonte/espaçamento), não os componentes.
4. **Fluxos/telas novas**: qualquer coisa além de estilizar as telas existentes (login, esqueci-senha, OTP, erro) é território de fork ou de Keycloakify.

## Recomendação

1. Criar `infra/keycloak/themes/aimob/login/` com `theme.properties` (`parent=keycloak.v2`, `styles=css/styles.css css/aimob.css`, `darkMode=false`), `resources/css/aimob.css` com os tokens do SPA, logo em `resources/img/` e IBM Plex em `resources/fonts/`.
2. Bind mount `./infra/keycloak/themes/aimob:/opt/keycloak/themes/aimob:ro` no serviço `identity` do `compose.yaml`; flags de desligar cache de tema só em override de dev.
3. Adicionar `"loginTheme": "aimob"` ao `aimob-realm.json`.
4. Não adotar Keycloakify; reavaliar apenas se surgir requisito de layout próprio na tela de login.
