# Workspace Rust do AIMOB

> **Documento histórico em parte.** Descreve a workspace de servidor que a [ADR 0040](../adr/0040-reconstrucao-rust-supabase.md) reorganizou e a [ADR 0042](../adr/0042-arquitetura-offline-tauri-sqlite.md) suspendeu. Não existem mais na `main` os executáveis `aimob-api`, `aimob-worker`, `aimob-migrate` e `aimob-lifecycle`, o crate `aimob-foundation`, o Compose e os comandos `rust:build:*` por plataforma. Os gates locais `verify:local` e `rust:deny` continuam em uso.

Esta workspace é a fundação dos executáveis server-side previstos na migração
incremental. `aimob-api`, `aimob-worker` e `aimob-lifecycle` continuam sem
rotas HTTP ou jobs produtivos. `aimob-migrate` continua sendo o único executor
de migrations; `aimob-lifecycle` é o único controlador da autoridade de
migrations e só produz efeito quando recebe explicitamente um plano de
ativação assinado.

## Estrutura

- `crates/aimob-foundation`: seam comum, side-effect-free, para metadados dos limites de processo;
- `crates/aimob-api`: binário reservado ao processo HTTP/aplicação;
- `crates/aimob-worker`: binário reservado ao processo de jobs duráveis;
- `crates/aimob-migrate`: binário reservado ao migrador administrativo one-shot;
- `crates/aimob-lifecycle`: binário reservado ao controlador de lifecycle.

Todos os pacotes usam a mesma versão de Rust declarada em `rust-toolchain.toml`
e o mesmo `Cargo.lock`. O lint de workspace proíbe `unsafe` próprio.

## Rastreabilidade

Esta entrega implementa a fundação da [#443](https://github.com/ale-arc/aimob-privado/issues/443)
e o controlador de ativação W0-X da [#460](https://github.com/ale-arc/aimob-privado/issues/460),
e mantém o encadeamento declarado na [decisão #433](https://github.com/ale-arc/aimob-privado/issues/433),
na [especificação #439](https://github.com/ale-arc/aimob-privado/issues/439) e na
[ADR 0039](https://github.com/ale-arc/aimob-privado/blob/main/docs/adr/0039-ordem-das-ondas-de-migracao-e-retirada-dos-runtimes.md).
As [ADRs 0032](../adr/0032-rust-como-runtime-alvo-do-backend-e-do-motor.md),
[0033](../adr/0033-protocolo-de-equivalencia-e-promocao-do-motor-rust.md),
[0034](../adr/0034-topologia-de-execucao-e-isolamento-dos-executaveis-rust.md),
[0035](../adr/0035-preservacao-historica-e-compatibilidade-na-migracao-rust.md)
e [0036](../adr/0036-fronteira-documental-rust-e-adapters-externos.md), presentes
neste checkout, registram as decisões que a workspace respeita.

## Pré-requisitos dos gates

Rust, `rustfmt` e Clippy são selecionados automaticamente pela toolchain
pinada. O verificador de dependências da lane local também é pinado por
versão para evitar atualização implícita. Ele cobre vulnerabilidades da base
RustSec (seção `advisories` do `deny.toml`), licenças, duplicatas e origens, e
por isso dispensa o `cargo audit`:

```text
cargo-deny 0.22.3
```

Instalação inicial:

```powershell
cargo install cargo-deny --version 0.22.3 --locked
```

No Linux, os mesmos comandos funcionam em um shell Bash.

## Gates locais

Os comandos abaixo são equivalentes no Windows e no Linux:

```text
cargo fmt --all --check
cargo check --workspace --all-targets --all-features --locked
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo test --workspace --all-features --locked --no-fail-fast
cargo test --workspace --all-targets --all-features --locked --no-fail-fast
cargo build --workspace --bins --release --locked
cargo deny check
```

Para executar a sequência sem montar comandos por shell, use
`bun run verify:local --release` (fmt, clippy, test e, com `--release`, o
build de release; o `clippy --all-targets` cobre o check) e, à parte,
`bun run rust:deny`:

```text
bun run verify:local --release
bun run rust:deny
```

Sem variável adicional, o build usa o target nativo do host. Para selecionar
explicitamente um target instalado, defina `AIMOB_RUST_TARGET` antes de
executar a sequência, por exemplo `x86_64-pc-windows-msvc` ou
`x86_64-unknown-linux-gnu`. Nesse modo, check, Clippy, compilação dos testes
(`--no-run`) e build release usam o target escolhido; os gates de execução dos
testes continuam no host, pois executar um binário estrangeiro exige um
runner configurado.

Para a matriz explícita dos dois targets, instale os targets no ambiente que
possui o linker correspondente e execute:

```text
bun run rust:build:platforms
```

Também é possível validar uma plataforma por vez com `bun run
rust:build:windows` ou `bun run rust:build:linux`. O script recusa targets
ausentes, usa os triples fixos acima e compila os quatro bins com `--locked`;
assim, uma execução parcial não é reportada como build Windows/Linux completo.

Esses gates verificam compilação e dependências; não constituem qualificação,
release, cutover, retirement ou ativação de autoridade.

## `aimob-migrate`

O binário aceita somente uma ação explícita:

```text
aimob-migrate --check [--migrations-dir PATH]
aimob-migrate --apply [--migrations-dir PATH]
```

`--check` apenas descobre e valida os arquivos SQL. `--apply` exige
`AIMOB_MIGRATION_PRINCIPAL` (o principal dedicado `aimob_migrate` no perfil
Compose local), confere que `session_user` e `current_user` são o
mesmo principal, adquire `pg_try_advisory_lock` na sessão e executa cada
migration em sua própria transação. O mesmo script mantém o gap 036, os
checksums, os baselines legados reconhecidos e a atualização única do checksum
histórico da 026.

Antes de aplicar, o binário também exige `AIMOB_MIGRATION_MANIFEST_SIGNER`,
`AIMOB_MIGRATION_MANIFEST_SIGNATURE` e
`AIMOB_MIGRATION_MANIFEST_SIGNED_HASH`. O `--check` imprime o hash canônico do
manifesto para que o envelope assinado seja produzido pelo fluxo de
governança; a execução recusa um hash assinado que não corresponda exatamente
à lista de arquivos descoberta.

No `compose.yaml`, `database-migrations` constrói a imagem de
`crates/aimob-migrate/Dockerfile` e recebe `/migrations:ro`. Após W17-C1,
`api` e `worker` também constroem imagens Rust (`crates/aimob-api/Dockerfile`,
`crates/aimob-worker/Dockerfile`) no lugar dos predecessores NestJS/Python.
O serviço `database` não monta o runner shell nem executa migrations no
`docker-entrypoint-initdb`. O runner shell permanece versionado apenas para os
testes de compatibilidade histórica sob custódia.

## `aimob-lifecycle`

O controlador aceita somente ações explícitas:

```text
aimob-lifecycle --check --plan PATH
aimob-lifecycle --activate --plan PATH
aimob-lifecycle --readback --group CG-MIGRATIONS
aimob-lifecycle --retire --plan PATH --evidence PATH
```

`--check` valida localmente o plano, a decisão `authority-activation`, o
`cutover-manifest`, seus hashes canônicos e a compatibilidade do sucessor
Rust; não abre uma sessão. `--activate` exige o mesmo plano, percorre
serialmente `begin → freeze → drain → CAS → readback → smoke → receipt` e
confere o readback final do registry. O plano W0 de migrations não pode levar
trabalho, transferência ou cancelamento: o predecessor fica fora de execução
produtiva e não há dual-run.

O adapter PostgreSQL preserva a credencial de conexão fornecida pelo operador,
fixa `PGAPPNAME=aimob-lifecycle` e, em cada chamada, executa primeiro
`SET SESSION AUTHORIZATION 'aimob_lifecycle'`; exige
`AIMOB_LIFECYCLE_PRINCIPAL=aimob_lifecycle` e não registra a credencial pelo
binário. Quando o plano informa `deadlineAt`, o adapter aplica o orçamento
restante como `statement_timeout` e `lock_timeout` e encerra o processo
`psql` se ele não terminar dentro do prazo. `--readback` chama
somente `migration_authority_read_group` e confirma que todos os scopes estão
autoritativos sob uma única instância e um único principal.

Falhas de freeze ou drain acionam o abort idempotente antes do CAS. Depois
do CAS não há desfazimento automático: o mesmo plano deve ser reconciliado
por readback, sem fallback para o predecessor.

O serviço Compose não executa `--activate` automaticamente. A existência do
comando também não autoriza por si só cutover, release, retirement, deploy ou
limpeza: a execução depende do plano assinado e de autorização operacional
explícita. O runner shell continua preservado apenas como predecessor offline,
recuperável e coberto pelo corpus histórico até o recibo de retirement da
[issue #461](https://github.com/ale-arc/aimob-privado/issues/461).

`--retire` é o atuador manual e fail-closed de W0-R. Ele aceita somente
`CG-MIGRATIONS`/`migrations.apply` e exige dois artefatos distintos: o plano
assinado e o relatório operacional assinado indicado por `--evidence`. O hash
do relatório e a prova de ausência nele contida precisam estar vinculados à
decisão. A prova cobre startup, cron, CLI e principal produtivo do migrador
shell; declaração embutida apenas no plano não é aceita.

No caminho autorizado, o controlador valida a janela composta, a recuperação,
a custódia arquivística e o envelope recuperável; confirma que
`migrations.apply` pertence exclusivamente à instância e ao principal esperados
de `aimob-migrate`; registra custódia e decisão; e chama a operação atômica da
migration `081`. Sob o mesmo lock usado pelo CAS de autoridade, essa operação
confere o hash e a identidade shell do envelope, revoga somente o predecessor,
confirma o snapshot autoritativo idêntico e persiste o relatório e o receipt no
evidence plane. `LegacyMigrationPredecessorRetired` só é devolvido pelo CLI
depois do readback exato desses artefatos. Não há CAS de `migrations.apply`: o scope continua
`authoritative`, no mesmo epoch, para que `aimob-migrate` possa aplicar as
migrations das ondas seguintes.

O plano, a evidência e o receipt recusam limpeza física; `run-migrations.sh`,
migrations, ledger, scripts e evidência histórica permanecem preservados.

O serviço Compose não chama `--retire`, e esta implementação não executa por
si só um retirement real. A operação exige plano/evidências assinados e
autorização operacional específica, separada de build, teste ou merge.
