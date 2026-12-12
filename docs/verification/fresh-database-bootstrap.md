# Verificação do bootstrap de banco novo

> **Documento histórico.** Descreve a arquitetura cliente-servidor suspensa pela [ADR 0042](../adr/0042-arquitetura-offline-tauri-sqlite.md). Os scripts, as migrações e o `compose.yaml` citados não existem na `main`.

Esta página descreve a guarda repetível contra regressões de provisionamento que só se manifestam em volume limpo — nunca em bancos já provisionados (motivação na issue #160; ver também o ADR 0009 sobre lacunas registradas no manifesto).

## O que a verificação cobre

O script `scripts/verify-fresh-bootstrap.mjs` mantém a prova histórica do
bootstrap legado em um banco descartável. O caminho produtivo do `compose.yaml`
é agora `database-migrations`, uma imagem construída a partir de
`crates/aimob-migrate/Dockerfile`; o helper desta página ainda usa o shell para
reproduzir a compatibilidade do predecessor até o retirement autorizado. Ao
final, o script confirma que:

- o ledger `aimob_internal.schema_migrations` termina na última versão do manifesto;
- o ledger tem uma entrada por arquivo do manifesto (lacunas registradas, como a versão 36, não contam);
- todas as entradas têm `installation_kind = 'applied'` — um volume limpo nunca deve receber baseline.

A verificação falha nos dois modos de regressão que a motivaram:

1. **Lacuna de numeração não registrada no manifesto** — a validação de contiguidade do runner aborta o initdb e o container sai antes de completar;
2. **Dependência órfã entre migrações** (uma migração que referencia objeto que nenhuma anterior cria) — o `psql --single-transaction` com `ON_ERROR_STOP` falha ao aplicar a migração e o container sai.

Em ambos os casos o script imprime os logs do container e retorna código de saída 1.

## Como executar

Requer Docker em execução. Nenhum serviço do projeto compose `aimob` é tocado; o container `aimob-fresh-bootstrap-check` não publica portas e é removido ao final.

```bash
bun run test:postgres:bootstrap
```

Variáveis de ambiente opcionais:

- `AIMOB_BOOTSTRAP_IMAGE` — imagem PostgreSQL (padrão `postgis/postgis:17-3.6-alpine`, a mesma do compose);
- `AIMOB_BOOTSTRAP_CONTAINER` — nome do container descartável;
- `AIMOB_BOOTSTRAP_TIMEOUT` — tempo limite em segundos (padrão 300);
- `AIMOB_MIGRATIONS_DIR` — diretório de migrações alternativo (útil para reproduzir os modos de falha);
- `AIMOB_KEEP_BOOTSTRAP_CONTAINER=1` — preserva o container para inspeção.

## Relação com as demais verificações

- `infra/database/test-legacy-upgrade.sh` cobre o caminho complementar: bancos criados antes do ledger recebem baseline e atualizam até a versão corrente;
- `scripts/verify-postgres-integration.mjs` provisiona e executa as suítes de integração; desde a #329 as duas verificações dividem o provisionamento em `scripts/support/throwaway-postgres.mjs`, para não haver dois caminhos de bootstrap envelhecendo em paralelo;
- esta verificação é a única que exercita o caminho de volume limpo do compose, onde as regressões das issues #158 e #159 ficaram invisíveis.
