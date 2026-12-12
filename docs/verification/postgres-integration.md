# Verificação das suítes de integração contra PostgreSQL

> **Documento histórico.** Descreve a arquitetura cliente-servidor suspensa pela [ADR 0042](../adr/0042-arquitetura-offline-tauri-sqlite.md). O comando `test:postgres`, os containers e as suítes de integração citados não existem na `main`.

Esta página descreve a verificação que faz **toda** suíte de integração executar contra ambiente provisionado em toda PR. A #328 provou o caminho com uma suíte só — a prova de concorrência da onda operacional (ADR 0013) —, a #329 acendeu as treze que ainda pulavam por falta de variável de banco, e a #369 acendeu a prova de PDF/A com Gotenberg e veraPDF.

Enquanto a #329 e a #369 estavam em curso, as bordas de identidade profissional (#336), de contração legada (#347), de validação de assurance (#345) e de relatórios PDF/A (#369) entraram na convenção única: ambiente descartável, um comando, um relatório sem suítes puladas.

## O que mudou, e por quê

Antes da #329, cada suíte batizava o próprio par de URLs: eram **onze pares de nomes diferentes** para as mesmas duas conexões. Cada nome novo era mais uma suíte que pulava em silêncio, porque quem provisionava o banco não o conhecia. E como pular sai `0` no runner de testes e no pytest, o CI passava verde sobre suítes que não executaram — algumas por meses.

Duas decisões removem a classe inteira do problema:

1. **Uma variável por papel, e não por suíte.** A convenção é `AIMOB_TEST[_<escopo>][_<papel>]_POSTGRES_URL`. As exceções, e o motivo de cada uma, estão abaixo.
2. **Quem exige banco não pula: reprova.** As suítes de integração saíram da rodada padrão e vivem num projeto próprio, que só roda provisionado. Uma variável ausente ali é defeito de provisionamento, e o helper levanta erro em vez de trocar `describe` por `describe.skip`.

O critério de quem entra na rodada provisionada é **o sufixo do arquivo**, não uma lista mantida à mão: `test/**/*.integration.spec.ts` do lado TypeScript, e o marcador `integration` do lado Python. Uma lista esquece, e a suíte esquecida volta a não rodar em lugar nenhum — foi assim que treze arquivos ficaram no escuro.

## As variáveis

| Variável | Papel | Banco |
| --- | --- | --- |
| `AIMOB_TEST_POSTGRES_URL` | dono do schema (`aimob`) | compartilhado, migrado |
| `AIMOB_TEST_API_POSTGRES_URL` | runtime `aimob_api` (`NOBYPASSRLS`) | compartilhado, migrado |
| `AIMOB_TEST_LEGACY_POSTGRES_URL` | dono do schema | **virgem**, sem migração |
| `AIMOB_TEST_WORKER_ADMIN_POSTGRES_URL` | dono do schema | fila do worker, migrado |
| `AIMOB_TEST_WORKER_POSTGRES_URL` | runtime `aimob_worker` | fila do worker, migrado |

### As duas exceções, e o motivo de cada uma

**O banco virgem** (`report-migration-upgrade.integration.spec.ts`). A suíte aplica ela mesma as migrações 001–009, semeia o estado herdado e só então roda a 010–017 por cima, para provar que o histórico sobrevive à atualização. Apontá-la ao banco já migrado reprovaria na primeira instrução, por objeto duplicado. A exceção é do **estado do schema**, não do nome do papel.

**A fila do worker** (`services/worker/tests/test_report_queue_postgres_integration.py`). O papel `aimob_worker` trabalha *sem contexto de organização* — é exatamente o que a suíte prova — e por isso enxerga todo trabalho enfileirado do banco. Um trabalho que outra suíte deixe na fila seria reivindicado por ela, e a asserção sobre qual trabalho a fila entrega deixaria de significar algo. A exceção é do **escopo do banco**: mesma convenção de papéis, banco próprio, migrado pelo mesmo runner.

Fora essas duas, toda suíte usa o par único.

## Uma semeadura só (#340)

O mesmo raciocínio das URLs vale para as três primeiras linhas que toda suíte precisa: organização, usuário e caso de avaliação. Ao juntar as suítes no par único ficou visível que **quase todas escreviam o próprio `INSERT`**, cada uma com as suas colunas e os seus rótulos. E o que envelhece calado é o lugar que ninguém tocou: uma coluna nova em `appraisal_cases` seria remendada onde quem mexeu estava olhando, e as demais continuariam escrevendo a forma antiga até reprovar por um motivo sem relação com o que provam.

Desde a #340 a semeadura vive em `apps/api/test/support/integration-postgres.ts`, em quatro funções:

| Função | Devolve | Para quê |
| --- | --- | --- |
| `seedOrganization(db, label, { name })` | o identificador | uma organização da rodada |
| `seedUser(db, label, { oidcSubject, displayName })` | o identificador | uma pessoa da rodada |
| `seedAppraisalCase(db, { organizationId, createdBy, label, title, purpose, objective })` | o identificador | um caso avulso, na organização que a chamada nomear |
| `seedTenant(db, label)` | `{ tenant, appraisalId }` | a composição das três, para quem quer só "uma organização com um caso" |

Duas escolhas de desenho carregam o resto:

- **O caso avulso é função própria, e `seedTenant` a usa.** Sem isso, quem precisasse de duas organizações e três casos — a prova de que a mesma chave de idempotência, o mesmo conteúdo de laudo e o mesmo lote de migração são independentes entre organizações — voltaria a escrever o `INSERT` à mão, porque `seedTenant` entrega uma organização com um caso.
- **A semeadura aceita o cliente, e não só o pool.** As suítes de dossiê e de laudo escrevem o caso de dentro da transação que já assumiu o papel restrito e a organização corrente, porque poder escrevê-lo por ali é parte do que elas provam.

**A exceção** é `report-migration-upgrade.integration.spec.ts`, a mesma do banco virgem e pelo mesmo motivo: ela semeia contra o schema **anterior** às migrações que ela própria aplica, e as colunas que estas funções escrevem ainda não existem na hora em que ela escreve.

Quem cobra isso é `apps/api/test/integration-seeding.spec.ts`, uma guarda que roda na rodada **sem** banco: ela varre os `test/**/*.integration.spec.ts` em disco e reprova qualquer `INSERT INTO organizations`, `users` ou `appraisal_cases` fora do módulo de suporte, com a exceção acima nomeada. A guarda também reprova se a varredura ficar vazia ou se o arquivo da exceção sumir — uma guarda que não encontra nada é verde que não prova nada.

## O que a verificação cobre

O script `scripts/verify-postgres-integration.mjs` mantém a prova histórica do
predecessor shell em bancos descartáveis. O caminho produtivo do
`compose.yaml` é o serviço `database-migrations`, construído a partir de
`crates/aimob-migrate/Dockerfile`; os helpers de integração continuam usando o
shell enquanto a compatibilidade do predecessor existir. Os papéis de runtime
são configurados pelos mesmos `configure-api-role.sh` e
`configure-worker-role.sh`, de modo que o Row Level Security continue sendo
exercitado.

Em seguida executa, contra esse banco:

- `apps/api` — cada `test/**/*.integration.spec.ts` em um processo `bun test` isolado, estritamente em série;
- Python — `pytest -m integration` sobre os `testpaths` inteiros, sem nomear arquivo. Nomear arquivo devolveria pela porta dos fundos a lista mantida à mão: uma suíte marcada amanhã ficaria desselecionada na rodada sem banco **e** fora desta, isto é, sem rodar em lugar nenhum.

O script falha em quatro modos:

1. **Uma suíte reprova** — inclusive as provas de concorrência: reexecuções simultâneas que atravessem o teto da Dead Letter, ou uma transição que reescreva campo alheio;
2. **Uma suíte sai pulada do relatório** — Bun e pytest saem `0` sobre teste pulado; o script lê os relatórios JUnit e reprova quando há qualquer pulado, para uma divergência de nome de variável não voltar a passar verde sem executar nada;
3. **Um arquivo não chega ao relatório** — o script lista em disco os arquivos que qualificam (o sufixo, de um lado; o marcador, do outro) e cobra cada um no relatório. Contar apenas "zero testes" deixaria passar a perda de catorze arquivos de quinze;
4. **O provisionamento não conclui** — o container sai antes da hora ou o tempo limite estoura; os logs do container são impressos.

## A armadilha da sonda de prontidão

A imagem com extensões espaciais roda os próprios scripts de inicialização contra um servidor **temporário**, e `pg_isready` já responde durante essa fase. Disparar qualquer coisa ali faz a criação da extensão colidir e o container morrer no meio das migrações. A espera deste script é pela **conclusão da inicialização**: as duas marcas de log (`Database migrations are current at version` e `PostgreSQL init process complete; ready for start up.`), e só então a sonda.

## Um banco para todas, e o que isso impõe

As suítes de TypeScript dividem um banco só, e por isso o runner inicia **um processo `bun test` por arquivo, em série**. Em paralelo, uma suíte veria o gatilho temporário que outra instala em `model_runs` ou `background_jobs`. Cada suíte já semeia identificadores próprios por rodada, de modo que o que uma deixa na tabela não alcança a asserção da outra — quando isso não bastar, como na fila do worker, a saída é banco próprio, e não paralelismo desligado em outro lugar.

## Como executar

Requer Docker em execução. Nenhum serviço do projeto compose `aimob` é tocado; os containers descartáveis publicam portas apenas em loopback e são removidos ao final.

```bash
bun run test:postgres
```

Variáveis de ambiente opcionais:

- `AIMOB_TEST_POSTGRES_IMAGE` — imagem PostgreSQL (padrão `postgis/postgis:17-3.6-alpine`, a mesma do compose);
- `AIMOB_TEST_POSTGRES_CONTAINER` — nome do container descartável de PostgreSQL;
- `AIMOB_TEST_POSTGRES_PORT` — porta local publicada para PostgreSQL (padrão 55432; a 5432 pode pertencer ao compose do desenvolvedor);
- `AIMOB_TEST_POSTGRES_TIMEOUT` — tempo limite do provisionamento em segundos (padrão 300);
- `AIMOB_TEST_GOTENBERG_IMAGE` — imagem Gotenberg (padrão `gotenberg/gotenberg:8.17.3`, a mesma do compose);
- `AIMOB_TEST_GOTENBERG_CONTAINER` — nome do container descartável de Gotenberg;
- `AIMOB_TEST_GOTENBERG_PORT` — porta local publicada para Gotenberg (padrão 53000);
- `AIMOB_TEST_REPORTS_IMAGE` — tag da imagem de teste Python (padrão `aimob-reports:test`);
- `AIMOB_PYTHON_INTEGRATION_RUNNER` — se definido como `host`, executa o pytest localmente no host em vez do container;
- `AIMOB_PYTHON` — interpretador da suíte Python no host (padrão: o `.venv` do repositório);
- `AIMOB_KEEP_TEST_POSTGRES_CONTAINER=1` — preserva os containers para inspeção.

O script imprime as URLs que provisiona para diagnóstico do container preservado. A execução
canônica permanece pelo orquestrador, pois ele compila os testes com TypeScript antes de entregá-los
ao Bun — requisito dos metadados de decorators do Nest:

```bash
bun run test:postgres
```

## No CI

O job `verify` de `.github/workflows/ci.yml` executa `bun run test:postgres` em toda PR. As demais etapas — `bun run test` e `pytest` — rodam sem ambiente externo e não recolhem suíte de integração nenhuma: é isso que mantém o relatório delas sem arquivo pulado por configuração ausente.

Todas as suítes de integração do repositório (incluindo banco de dados, filas e geração/validação de PDF/A via Gotenberg e veraPDF) executam e são validadas em toda PR (#369).

## Relação com as demais verificações

- `scripts/verify-fresh-bootstrap.mjs` cobre o provisionamento em si (ledger completo em volume limpo), sem executar suíte nenhuma. Ele divide com esta verificação o módulo `scripts/support/throwaway-postgres.mjs`, para não haver dois caminhos de bootstrap envelhecendo em paralelo (#337);
- esta verificação é a única que provisiona **e** executa suíte de integração, e por isso é a única que roda no CI. Uma borda nova não precisa de script nem de passo próprios: basta o sufixo do arquivo e a convenção de URLs.
