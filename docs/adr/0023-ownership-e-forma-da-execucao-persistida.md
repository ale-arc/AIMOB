# ADR 0023: ownership e forma da execução persistida

- Status: Accepted
- Data: 2026-08-26
- Escopo: AIMOB Urbano, persistência de execução de métodos, desacoplamento da fila do worker e integridade de histórico

## Contexto

A ADR 0005 §2 estabelece `MethodExecution` como o módulo proprietário de "snapshot de entrada, envelope, job/outbox, hashes, estados e índice de resultados", com a interface externa de "iniciar uma execução a partir de referências confirmadas e consultar seu estado/resultado sem revelar fila ou persistência". A §12 rejeita explicitamente o "acesso cruzado a repositórios/tabelas: o que se rejeita é o consumidor alcançar o estado de outro módulo e interpretá-lo por conta própria".

Apesar dessa definição, a implementação acumulou acoplamentos práticos:
1. A tabela `model_runs` continuava compartilhada diretamente entre a regressão linear comparativa, a busca de modelos e a vertical de fatores ([#133](https://github.com/ale-arc/aimob-privado/issues/133)), diferenciadas pelo `job_type`. Dois módulos da API (`model-runs` e `methods/comparative-factors`) escreviam diretamente na mesma tabela, sem que um deles fosse seu dono formal.
2. O adapter de transporte do worker em Python (`services/worker/src/aimob_worker/queue.py`) conhecia o nome da tabela `model_runs` em quatro instruções SQL de transição de fila (`claim`, `complete`, `fail` e `recover` por heartbeat expirado), propagando estado e resultado diretamente para a tabela de corridas.
3. Não havia uma declaração formal sobre o destino dos registros históricos e sobre a disciplina estrita de verificação contra PostgreSQL real para alterações na máquina de estados da fila.

A decisão foi tomada em sessão síncrona de wayfinding (grilling + domain modeling) na issue [Decidir a forma da execução persistida por vertical de método](https://github.com/ale-arc/aimob-privado/issues/301).

## Decisão

1. **`MethodExecution` é o dono exclusivo do estado e da persistência comum de execução.**
   A tabela de execuções persistidas pertence exclusivamente ao módulo `MethodExecution`. Nenhuma vertical de método (`methods/comparative-linear`, `methods/comparative-factors`, `model-searches`) escreve ou altera diretamente a tabela de execuções. As verticais compilam suas entradas canônicas, validam seus envelopes específicos de resultado e consomem a persistência e a consulta de estado exclusivamente através da interface publicada do repositório/serviço de `MethodExecution`.

2. **Desacoplamento do worker como adapter de transporte puro.**
   O worker em Python opera como adapter de transporte estritamente agnóstico à semântica de domínio dos métodos (ADR 0005 §11). Ele propaga as transições de fila (`claim`, `complete`, `fail`, `recover`) de `background_jobs` para a tabela gerenciada por `MethodExecution` vinculada por chave estrangeira (`model_run_id` / `execution_id`), sem inspecionar ou ramificar por tipo de método. A validação estrutural do resultado de cada vertical ocorre no NestJS através do respectivo schema de resultado tipado (ADR 0022).

3. **Preservação imutável de corridas históricas.**
   Todos os registros históricos das três verticais existentes (regressão linear, busca por modelos e fatores) permanecem preservados in-place na tabela de execução sob gestão do `MethodExecution`. A imutabilidade das execuções em estado terminal (`completed`, `failed`, `cancelled`) é estritamente mantida, assegurando que auditorias retrospectivas, reproduções determinísticas (ADR 0006) e laudos históricos permaneçam verificáveis.

4. **Verificação compulsória contra PostgreSQL real.**
   A conformidade da máquina de transições de execução e dos quatro caminhos da fila (`claim`, `complete`, `fail`, `recover`) é garantida por suítes de integração dedicadas executadas contra instância real de PostgreSQL/PostGIS provisionada (`test/**/*.integration.spec.ts` e `pytest -m integration` via `bun run test:postgres`). Seguindo a convenção de `docs/verification/postgres-integration.md`, as suítes de integração nunca pulam silenciosamente: a ausência de banco de dados resulta em falha ruidosa do teste e do pipeline de CI.

## Alternativas consideradas e recusadas

- **Tabela de execução isolada por vertical de método (`comparative_linear_runs`, `factor_treatment_runs`, `model_search_runs`):**
  Exigiria duplicar os comandos de propagação da fila SQL para cada nova vertical ou introduzir uma máquina de fila separada por método, aumentando o acoplamento do worker e a complexidade de manutenção sem ganho de isolamento de domínio.
- **Triggers PL/pgSQL no banco para sincronização indireta entre `background_jobs` e tabelas de execução:**
  Espalharia lógica de sincronização de ciclo de vida em procedimentos armazenados de banco, dificultando testes em memória e obscurecendo a rastreabilidade das transições no código da aplicação.
- **Consistência eventual via eventos/polling para atualização de execução:**
  Rejeitada pela ADR 0005 §1, pois gates de conformidade e conclusões de avaliação exigem verificação transacional imediata do estado de execução do método.
- **Particionamento ou migração destrutiva das corridas legadas:**
  Viola o princípio de imutabilidade de registros históricos e auditoria do AIMOB.

## Consequências

- A persistência de execuções de fatores (`PostgresFactorTreatmentRepository`) e das demais verticais converge para o repositório publicado por `MethodExecution` (`PostgresModelRunRepository` / `MethodExecutionRepository`).
- A implementação concreta dessas mudanças é endereçada e verificada em PostgreSQL real pelo ticket [#302](https://github.com/ale-arc/aimob-privado/issues/302).
- Novas verticais de métodos adicionadas em ondas futuras (custo, renda, DEA, redes neurais) reutilizarão o seam comum de execução sem necessidade de alterações no worker ou criação de tabelas paralelas de controle de fila.
