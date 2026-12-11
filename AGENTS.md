## Mapa do repositório

`apps/web` (React, fala só com a interface `AimobClient`) → `apps/desktop` (Tauri v2, IPC) → `crates/aimob-core` (domínio, SQLite, blobs) → `crates/aimob-engine` (cálculo puro, DOCX). Os contratos compartilhados ficam em `packages/contracts`, os perfis normativos em `normative/` e o protocolo IPC em `protocols/ipc/`. O diagrama completo está no [README](README.md#arquitetura-alvo).

## Engineering principles

Adote sempre os princípios de engenharia: modularidade, alta coesão, baixo acoplamento, abstração, separação de interesses, DRY, KISS e Clean Code.

## Agent skills

### Issue tracker

Issues e PRDs são rastreados no GitHub Issues deste repositório (`ale-arc/AIMOB`). Veja `docs/agents/issue-tracker.md`.

Até 11/12/2026 o trabalho correu em `ale-arc/aimob-privado`, hoje arquivado e somente leitura. Um `#N` citado em commit, ADR ou código anterior a essa data é de lá, não daqui: leia com `gh api repos/ale-arc/aimob-privado/issues/<n>`. Nada novo vai para o privado.

### Triage labels

A triagem usa os cinco rótulos canônicos padrão. Veja `docs/agents/triage-labels.md`.

### Domain docs

A documentação de domínio usa o layout single-context: `CONTEXT.md` e `docs/adr/` na raiz. Veja `docs/agents/domain.md`.

### Rotina local do agente

Para validar antes da publicação, verificar a instalação de skills ou recuperar chamadas de ferramentas sem resposta, consulte `docs/agents/local-workflow.md`.

### CI e GitHub Actions

GitHub Actions atingiu a cota de minutos e não deve ser utilizado nem ter gatilhos automáticos habilitados.
- Não crie ou reative gatilhos de CI (`push`/`pull_request`) no GitHub Actions.
- Todas as validações de código (testes, tipagem, linting e build) devem ser executadas e verificadas localmente. `bun run verify:local` cobre as quatro, com as trilhas JS e Rust em paralelo, e é o que o hook `pre-push` executa. Ele só roda as trilhas que o diff contra `origin/main` pede; `--full` força as duas. O build de release fica de fora; acrescente `--release` quando a mudança mexer em perfil, `cfg` ou build, e antes de gerar uma versão.

### Armadilhas

- `typecheck` tem dois passes: o do TypeScript e o `cargo check`. Rodar `tsc` à mão cobre só parte. Use `bun run typecheck`.
- Alterar `ASSEMBLY_VERSION` (`crates/aimob-core/src/reports.rs`) muda `protocols/ipc/0.1.0/wire-fixtures.json`. Rode `cargo test -p aimob-desktop`.
- Há três numerações do tipo "próximo número livre" que colidem entre PRs paralelos: `MIGRATIONS` (`crates/aimob-core/src/sqlite/migrations.rs`), ADRs (`docs/adr/`) e perfis em `normative/`. Confira contra `origin/main` antes de abrir o PR.
- O fechamento automático de issue só funciona em inglês: escreva `Closes #N`, não "Fecha #N".
