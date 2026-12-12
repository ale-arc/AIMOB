# Contribuindo com o AIMOB

Obrigado pelo interesse. O AIMOB é um aplicativo desktop de avaliação de imóveis urbanos pelo método comparativo direto, com inferência estatística auditável segundo a ABNT NBR 14653. Leia o [README](README.md) para a arquitetura e o [CONTEXT.md](CONTEXT.md) para o vocabulário do domínio.

## Antes de começar

- Para mudanças grandes, abra uma issue antes do código e descreva o problema. Decisões de arquitetura ficam registradas em [`docs/adr/`](docs/adr/).
- Vulnerabilidades não vão para issue pública: siga o [SECURITY.md](SECURITY.md).
- Não envie texto de norma ABNT, dados de clientes, laudos reais nem amostras de mercado identificáveis. Fixtures usam dados sintéticos ou descaracterizados.

## Ambiente

Os pré-requisitos estão no [README](README.md#pré-requisitos-locais-windows). Depois de clonar:

```sh
bun install
bun run dev:desktop
```

## Validação

A CI do GitHub Actions roda as mesmas trilhas em todo PR, mas valide antes localmente. Antes de abrir o PR, rode

```sh
bun run verify:local
```

Ele cobre testes, tipagem (TypeScript e `cargo check`), lint e build, e só executa as trilhas JS e Rust que o diff contra `origin/main` pede. Use `--full` para forçar as duas e `--release` quando a mudança mexer em perfil, `cfg` ou build. Detalhes em [`docs/agents/local-workflow.md`](docs/agents/local-workflow.md).

## Pull requests

- Um assunto por PR, com testes que cubram o comportamento novo ou corrigido.
- Mensagens de commit no formato `tipo(escopo): descrição`, como no histórico (`feat`, `fix`, `perf`, `refactor`, `docs`, `test`, `chore`).
- Para fechar uma issue automaticamente, escreva `Closes #N` em inglês na descrição.
- Revise o diff contra os [padrões de código](CODING_STANDARDS.md) e a issue, e registre o resultado na seção "Revisão" do PR.
- Migrações, ADRs e perfis normativos usam o próximo número livre e colidem entre PRs paralelos. O gate acusa ADR e perfil repetidos; a migração (`crates/aimob-core/src/sqlite/migrations.rs`) se confere à mão contra `origin/main`.

## Licença das contribuições

Ao enviar uma contribuição, você concorda que ela seja distribuída sob a mesma licença do projeto, a [GNU AGPL-3.0](LICENSE).
