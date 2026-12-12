# AIMOB (Edição Offline-First)

Plataforma de avaliação de imóveis urbanos em reformulação para operar como aplicativo desktop **offline-first** em **Tauri v2 + Rust + SQLite**, sem depender de Docker, Supabase ou serviços externos. Decisão arquitetural: [ADR 0042](docs/adr/0042-arquitetura-offline-tauri-sqlite.md) (trilha [#684](https://github.com/ale-arc/aimob-privado/issues/684)).

> **Preservação para retorno online/multi-empresa:** A arquitetura anterior (Rust + Supabase self-hosted, [ADR 0040](docs/adr/0040-reconstrucao-rust-supabase.md)) permanece preservada na branch `agents/arquitetura-execucao-congelada`. Esta branch isola o núcleo matemático, o domínio e a interface por fronteiras limpas (`aimob-engine`, traits em `aimob-core` e `AimobClient` em `apps/web`) para viabilizar a retomada futura.

## Arquitetura alvo

```mermaid
flowchart LR
  UI["React + TypeScript (apps/web)"] -->|"AimobClient (interface)"| IPC["Tauri v2 IPC (apps/desktop)"]
  IPC --> CORE["crates/aimob-core (domínio, casos, SQLite, blobs locais)"]
  CORE --> ENG["crates/aimob-engine (cálculos puros + DOCX nativo)"]
```

| Componente | Responsabilidade |
|---|---|
| `crates/aimob-engine` | Biblioteca Rust pura: regressão, busca de modelos, fatores, fórmulas financeiras e montagem determinística de DOCX |
| `crates/aimob-core` | Domínio, importação de amostra, execução direta de métodos, enquadramento, adoção, geração DOCX, persistência SQLite (WAL) e arquivos locais por SHA-256 |
| `apps/desktop` | Shell Tauri v2 para Windows com ponte IPC sobre `aimob-core` |
| `apps/web` | Interface React 19 / TypeScript / Vite / Effect Schema comunicando via interface `AimobClient` (`TauriClient` em runtime) e contratos de `packages/contracts` |

## Pré-requisitos locais (Windows)

Sem Docker ou containers Linux:
- **Bun canary** (`bun@1.5.0-canary.1+a3a0123c9`; instale com `bun upgrade --canary`), que traz o `bun lint` no lugar do ESLint, e **Node** (`>=24`, para Vite)
- **TypeScript 7** (compilador nativo), instalado pelo `bun install`; `@types/*` entram só pelo campo `types` de cada `tsconfig`
- **Rust toolchain** definido em [`rust-toolchain.toml`](rust-toolchain.toml) (via `rustup`) e Microsoft C++ Build Tools / WebView2 (nativo no Windows)
- **cargo-nextest**, que roda os testes Rust do `rust:test` (`cargo install --locked cargo-nextest`)
- **sccache**, recomendado: cache de compilação compartilhado entre checkouts e worktrees (`cargo install --locked sccache`; configuração em [Rotina local do agente](docs/agents/local-workflow.md#cache-de-compilação-rust))

```powershell
bun install
bun run dev
```

Para executar o shell desktop Tauri v2 em desenvolvimento ou gerar o executável/instalador Windows (NSIS):

```powershell
bun run dev:desktop
bun run build:desktop
```

O empacotamento gera o executável nativo e o instalador NSIS em `apps/desktop/src-tauri/target/release/` e `apps/desktop/src-tauri/target/release/bundle/nsis/` (ou em `target/release/` quando o workspace Cargo compartilha o diretório raiz `target/`).

## Armazenamento local e backup (Windows)

No aplicativo desktop (`identifier`: `br.com.aimob.desktop`), os dados ficam armazenados exclusivamente na máquina local sob o diretório de dados do aplicativo (`%APPDATA%\br.com.aimob.desktop\` no Windows):

- `aimob.db` (e sidecars `-wal`/`-shm`): banco SQLite em modo WAL com perfil local do avaliador, avaliações, revisões imutáveis, execuções, enquadramentos, decisões e laudos;
- `blobs\sha256\`: anexos de evidência (PDF/PNG/JPEG) e laudos DOCX gerados, endereçados por hash SHA-256;
- `backups\`: cópias automáticas de segurança criadas antes de aplicar uma restauração (`aimob-pre-restore-*.zip`) ou uma atualização (`aimob-pre-update-*.zip`) e, por padrão, os backups periódicos (`aimob-periodic-*.zip`);
- `periodic-backup-preferences.json`: preferência do backup periódico desta máquina;
- `preview-cache\`: arquivos materializados e verificados por SHA-256 para abertura no aplicativo padrão do sistema.

Os comandos **Exportar backup** e **Restaurar backup** produzem e verificam pacotes `.zip` contendo:
1. Snapshot consistente do SQLite gerado via `VACUUM INTO` (`aimob.db`), evitando cópia inconsistente com o WAL ativo;
2. Todos os arquivos referenciados em `blobs/sha256/`;
3. `manifest.json` (formato v1) com versão, timestamp, contagens e hashes SHA-256 de cada arquivo. Na restauração, o manifesto e todos os hashes SHA-256, integridade SQLite (`PRAGMA integrity_check` / `foreign_key_check`) e referências de blobs são verificados integralmente antes da criação do backup de segurança e substituição atômica dos dados.

O **backup periódico** usa a mesma exportação. Ao abrir, o aplicativo grava um pacote novo em segundo plano se o último for mais antigo que o intervalo, confere o pacote e só então apaga os periódicos mais antigos. Por padrão ele vem ligado, com intervalo diário e os 7 mais recentes mantidos em `backups\`; o botão **Backup periódico** muda isso, inclusive a pasta, que pode ficar em outro disco.

## Costuras explícitas para retorno online / multi-empresa

A refatoração offline preserva fronteiras estáveis para retomar a arquitetura online/multi-empresa ([ADR 0040](docs/adr/0040-reconstrucao-rust-supabase.md), preservada na branch `agents/arquitetura-execucao-congelada`):

- **`crates/aimob-engine`**: núcleo matemático e montagem DOCX 100% puros, sem dependência de SQLite, HTTP ou WebView;
- **Traits em `crates/aimob-core`**: `AppraisalStore` e `BlobStore` desacoplam as regras de domínio do SQLite/disco local;
- **Porta `AimobClient` em `apps/web`**: a interface depende apenas do contrato `AimobClient` (plugada a `TauriClient` via IPC), permitindo conectar um futuro cliente HTTP/Supabase sem reescrever a bancada;
- **Suítes de conformidade das portas**: cada costura tem uma régua que todo adaptador novo precisa passar antes de entrar ([#809](https://github.com/ale-arc/aimob-privado/issues/809)):
  - `AppraisalStore` e `BlobStore`: `aimob_core::conformance`, atrás da feature Cargo `conformance`. O adaptador ativa a feature nas suas dev-dependencies e invoca `aimob_core::appraisal_store_conformance!(fábrica)` ou `aimob_core::blob_store_conformance!(fábrica)`, que geram um `#[test]` por garantia. `SqliteStore` e `LocalFsBlobStore` rodam as suítes em `crates/aimob-core/tests/port_conformance.rs`;
  - `AimobClient`: os casos de comportamento ficam em `apps/web/src/client/contract/cases.ts`, e `describeAimobClientContract(nome, fábrica)` os registra no `bun test`. Rodam contra o `MemoryAimobClient` em `bun run test` e contra o `TauriClient` do aplicativo empacotado em `bun run test:e2e`, de modo que o fake não diverge do núcleo sem que um dos dois reprove;
- **Formato de backup portável**: `manifest.json` + UUIDs estáveis + snapshots congelados + hashes canônicos SHA-256 viabilizam futura importação/sincronização de casos offline em organizações no backend online.

## Validação local

As validações rodam localmente e, a cada PR e push na `main`, também no GitHub Actions (`.github/workflows/ci.yml`):

```powershell
bun run test
bun run typecheck
bun run lint
bun run build
```

O lint de JS/TS é o `bun lint`, configurado na seção `[lint]` do [`bunfig.toml`](bunfig.toml). Como `bun lint` executa o script `lint` do `package.json` quando ele existe, o script `js:lint` chama `bun lint --no-script`; sem a flag, ele voltaria ao script `lint`.

Cada um dos quatro é composto de scripts por linguagem (`contracts:build`, `js:*` e `rust:*`), que também podem ser chamados sozinhos. Para o gate inteiro:

```powershell
bun run verify:local
```

O `verify:local` roda o `version:check` e o `numbering:check` e então duas trilhas em paralelo: JS (`contracts:build`, `js:lint`, `js:typecheck`, `js:test`, `js:bundle`) e Rust (`rust:fmt`, `rust:clippy`, `rust:test`, `rust:reference`). Tudo o que chama `cargo` fica na trilha Rust, inclusive a campanha de referência, para as duas trilhas não disputarem o lock da `target`. Cada trilha para no primeiro passo que falha e mostra a saída dele. O `rust:check` e o build de release ficam de fora: o `clippy --all-targets` já cobre o primeiro, e o segundo só pega erros do próprio perfil. `bun run verify:local --release` acrescenta o build de release ao fim. O gate roda com prioridade de CPU abaixo do normal, para a máquina continuar respondendo; `AIMOB_GATE_PRIORITY=normal` a mantém ([detalhes](docs/agents/local-workflow.md#prioridade-de-cpu)). No máximo dois gates rodam ao mesmo tempo na máquina, e os demais esperam a vez; `AIMOB_GATE_LIMIT` muda o número ([detalhes](docs/agents/local-workflow.md#limite-de-gates-simultâneos)). Uma árvore já aprovada não roda de novo, como no `pre-push` logo depois de um gate manual; `--fresh` força a repetição ([detalhes](docs/agents/local-workflow.md#gate-de-código)).

Cada trilha só roda se o diff contra `origin/main` (commits da branch, mudanças não commitadas e arquivos novos) tocar algo que ela verifica: uma mudança só de documentação não roda nenhuma, uma só em `apps/web` dispensa a Rust e uma só em `crates/` dispensa a JS. O gate diz qual arquivo puxou cada trilha. Um caminho sem regra roda as duas, e sem Git, sem `origin/main` ou com diff vazio o gate é completo. `bun run verify:local --full` ignora o diff. As regras estão em [`scripts/agents/gate-scope.mjs`](scripts/agents/gate-scope.mjs).

O `bun install` instala um hook `pre-push` que roda esse mesmo comando antes de cada push. Um `pre-push` que já exista é preservado. Para remover o hook, use `bun run hooks:remove`; para pular uma vez, `git push --no-verify`.

### Teste de fumaça do aplicativo empacotado

`bun run test:e2e` compila o executável de release (sem instalador nem assinatura) e o dirige por WebDriver pelo caminho feliz: perfil, avaliação, amostra, regressão, enquadramento, decisão, laudo DOCX, backup, restauração e varredura de órfãos na reabertura. Roda com dados num diretório temporário, sem tocar o `%APPDATA%` do usuário, e reprova em qualquer erro do console da WebView, inclusive violação de CSP. O `verify:local` roda só o começo dele (`bun run test:e2e:smoke`), e só quando o diff toca `apps/desktop` ou `apps/web`; `--e2e` força o roteiro completo e `--no-e2e` pula.

Só roda no Windows, com o `tauri-driver` instalado (`cargo install tauri-driver --locked`). O `msedgedriver` da versão da WebView2 é baixado da Microsoft e conferido na primeira vez. Detalhes e variáveis em [docs/agents/local-workflow.md](docs/agents/local-workflow.md#teste-de-fumaça-do-aplicativo-empacotado).

## Versão do produto

A versão (SemVer) tem uma fonte só: `[workspace.package] version` no `Cargo.toml`. Os crates a herdam, o `tauri.conf.json` omite `version` para que o Tauri leia a do crate do shell e os `package.json` são espelhos. `bun run lint` (e portanto `verify:local`) reprova se algum espelho divergir. Para mudar a versão de uma vez:

```powershell
bun run release:bump 0.2.0
```

O aplicativo mostra a versão do app, do motor e do esquema do banco em **Sobre**.

## Release local e atualizações

O release do instalador Windows roda localmente, fora do GitHub Actions:

```powershell
bun run release:windows --notes notas-0.2.0.md
```

O script compila com `tauri build`, assina o executável e o instalador NSIS com o `signtool` do Windows SDK (via `bundle.windows.signCommand`) e reprova se `signtool verify /pa` não validar algum dos dois. Os artefatos ficam em `target/release-windows/<versão>/`. Sem certificado ele recusa; `--unsigned` gera um build de teste, que não deve ser distribuído.

| Variável | Para quê |
| --- | --- |
| `AIMOB_SIGN_CERT_THUMBPRINT` | Impressão SHA-1 do certificado de assinatura de código no repositório do Windows (preferível: a chave fica protegida pelo sistema ou pelo token). |
| `AIMOB_SIGN_PFX` e `AIMOB_SIGN_PFX_PASSWORD` | Alternativa: arquivo `.pfx` e senha. A senha vai ao `signtool` na linha de comando (`/p`); o log do script a mostra como `***`, mas ela continua visível para quem lista os processos da máquina durante a assinatura. |
| `AIMOB_SIGN_TIMESTAMP_URL` | Servidor de carimbo de tempo RFC 3161 (padrão DigiCert). Sem carimbo, a assinatura expira com o certificado. |
| `AIMOB_SIGNTOOL` | Caminho do `signtool.exe`, se não for o mais novo do Windows SDK. |
| `AIMOB_UPDATER_PUBKEY` | Chave pública do updater, embutida no binário. |
| `AIMOB_UPDATER_ENDPOINT` | URL `https` do `latest.json` que o aplicativo consulta. |
| `AIMOB_RELEASE_BASE_URL` | URL `https` da pasta onde o instalador ficará para download. |
| `TAURI_SIGNING_PRIVATE_KEY` e `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | Chave privada do updater (conteúdo ou caminho) e senha. |

As quatro variáveis do updater vão juntas: com elas, o build sai com canal de atualização, e o script grava o instalador, sua assinatura `.sig` e o `latest.json`. Sem nenhuma, o aplicativo não procura atualizações, e **Sobre** diz isso. Para publicar como GitHub Release, crie a release `v<versão>` com o instalador, o `.sig` e o `latest.json`, e use como endpoint a URL estável `https://github.com/<dono>/<repo>/releases/latest/download/latest.json`.

### Atualização no aplicativo

- Na abertura (se a preferência em **Sobre** permitir) e pelo botão **Procurar atualizações**, o aplicativo lê o `latest.json`. Havendo versão nova, mostra a versão e as notas e só instala quando o usuário confirma.
- Sem rede, a consulta falha em silêncio: o log de diagnóstico registra a categoria da falha e o trabalho segue.
- Antes de instalar, o aplicativo baixa o pacote, confere a assinatura com a chave pública embutida (um pacote adulterado é descartado) e grava um backup completo em `backups\` (`aimob-pre-update-<versão>-<data>.zip`). Só então inicia o instalador, que fecha o aplicativo.
- A preferência **Procurar atualizações ao abrir o AIMOB** vale para esta máquina e fica em `update-preferences.json`, no diretório de dados.

### Guarda das chaves

- Prefira assinar por impressão digital: importe o `.pfx` uma vez no repositório de certificados do Windows (`certutil -user -importpfx aimob.pfx`, que pede a senha só nessa hora) e defina `AIMOB_SIGN_CERT_THUMBPRINT`. O script passa então `/sha1 <impressão>` ao `signtool`, e nenhuma senha aparece na linha de comando.
- Gere o par do updater uma vez, fora do repositório: `bun run --filter @aimob/desktop tauri signer generate -w <pasta segura>\aimob-updater.key`. Use senha.
- A chave privada do updater e o certificado de assinatura de código nunca entram no repositório nem em variáveis persistentes do sistema. Defina-as só na sessão do release e guarde cópia cifrada fora desta máquina. Sem a chave privada, nenhuma atualização futura poderá ser assinada para quem já instalou.
- Prefira certificado em token ou serviço (EV, Azure Trusted Signing) a um `.pfx` no disco.

### Se a chave do updater vazar

Quem tiver a chave privada pode publicar um pacote que as instalações existentes aceitam como legítimo, desde que controle o endpoint ou o download. A assinatura Authenticode do instalador continua sendo uma segunda barreira.

1. Gere um par novo e publique imediatamente um release assinado com a chave **antiga**, embutindo a chave pública **nova**. As instalações que atualizarem passam a confiar só na nova.
2. Daí em diante assine apenas com a nova; destrua a antiga.
3. Se o endpoint também foi comprometido, troque-o no mesmo release e avise os usuários para reinstalar manualmente a partir do instalador assinado com o certificado Authenticode.
4. Registre o incidente e a data a partir da qual só a chave nova vale.

## Garantias e limites

Valores financeiros/adotados usam strings decimais e `rust_decimal`; estimativas estatísticas usam ponto flutuante. Valores legitimamente não computáveis trafegam como `null` com motivo de diagnóstico, jamais como `0`. Nenhum grau global de fundamentação é concedido automaticamente: diagnósticos calculados, enquadramento candidato e geração de DOCX não equivalem a homologação normativa nem substituem a revisão técnica do profissional responsável.

O repositório não distribui o texto das normas ABNT. Os perfis em `normative/` citam apenas seções e tabelas; quem usa o AIMOB precisa de um exemplar licenciado da norma.

## Contribuindo

Veja [CONTRIBUTING.md](CONTRIBUTING.md). Vulnerabilidades seguem o processo de [SECURITY.md](SECURITY.md), nunca uma issue pública.

## Licença

Copyright © 2026 Alexandre (ale-arc).

O AIMOB é software livre: você pode redistribuí-lo e modificá-lo nos termos da [GNU Affero General Public License, versão 3](LICENSE) (`AGPL-3.0-only`). Quem oferecer uma versão modificada a usuários por rede, inclusive como serviço, deve disponibilizar a eles o código-fonte correspondente. O programa é distribuído sem nenhuma garantia; veja a licença para os detalhes.
