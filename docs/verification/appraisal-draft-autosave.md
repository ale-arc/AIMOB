# Homologação do rascunho versionado

> **Documento histórico em parte.** A [ADR 0042](../adr/0042-arquitetura-offline-tauri-sqlite.md) suspendeu a arquitetura cliente-servidor em que esta verificação rodou. Deixaram de valer a API, o salvamento automático no servidor, os papéis, a RLS, o PostgreSQL, o Compose, o `test:postgres`, o benchmark e o smoke citados. A recusa de gravação sobre revisão obsoleta e o histórico de revisões continuam no produto, sobre `aimob-core` e SQLite.

Esta página descreve como verificar o trabalho editável do método comparativo antes do cálculo. Ela não substitui a conferência estatística ou normativa por profissional habilitado.

## Estados e garantias

O navegador apresenta `saved`, `dirty`, `saving`, `retrying`, `conflict` e `error`. O salvamento aguarda 800 ms após a última edição; `Salvar agora`, mudança de etapa, busca e cálculo forçam o envio pendente. Falhas de rede, HTTP 429, 502 e 503 admitem até três novas tentativas com espera progressiva e jitter. Validação, autorização e conflito não são repetidos.

Não existe modo offline. Enquanto houver trabalho não confirmado, o navegador mantém o documento local em memória e mostra o aviso nativo ao sair. Uma falha de energia, fechamento forçado ou limpeza da página pode perder somente esse conteúdo ainda não confirmado.

O servidor usa `expectedRevision`, hash SHA-256 e `requestId` UUID. Respostas ambíguas de rede, `5xx` ou `2xx` com recibo malformado preservam exatamente o lote e o UUID; somente um `4xx` explícito libera correção com novo UUID. Duas sessões nunca aplicam política de último salvamento vencedor: a primeira confirma e a segunda recebe `DRAFT_REVISION_CONFLICT`. Em conflito, o avaliador pode:

1. recarregar o servidor, descartando explicitamente o conteúdo local;
2. duplicar a revisão-base confirmada com os intents públicos locais em nova avaliação;
3. copiar o resumo técnico para conferência.

O histórico mantém 50 revisões recuperáveis. Restaurar cria nova revisão, reconcilia e verifica integralmente o estado ativo/arquivado e exige justificativa. Arquivar um comparável cria lápide corrente e evento permanente com snapshot, evidência, posição global e motivo; as posições são únicas no arranjo ativos+lápides, preservando a ordem mesmo quando elementos são arquivados em revisões diferentes. Leituras rejeitam schema inválido, ID divergente ou hash adulterado. Upsert do mesmo ID é rejeitado até restauração explícita, ciclos públicos de arquivar/restaurar o mesmo ID recebem `422`, e a função SQL só consome a lápide quando a revisão já contém o elemento ativo compatível. A tela Dados carrega as lápides por uma chave compartilhada. Importação e biblioteca usam a mesma substituição autoritativa: bloqueiam qualquer fetch concorrente, confirmam primeiro a fila local por `flush`, refazem a leitura das lápides e somente então restauram IDs arquivados e enfileiram o alvo. Save, restauração, duplicação e restauração histórica invalidam esse inventário. A restauração dedicada retorna referência confirmada e resultado de hidratação; se o recibo for confirmado e o `GET` autoritativo falhar, a tela exige recarga, interrompe a substituição, mantém o diálogo aberto e bloqueia edição/flush do documento obsoleto. Os adaptadores em memória e PostgreSQL preservam os mesmos metadados autoritativos da duplicação. Os ledgers de auditoria e arquivamento permanecem após a expiração do material recuperável.

## Papéis, limites e validação

- `administrator` e `evaluator`: consultam, salvam, restauram e duplicam;
- `reviewer`: consulta rascunho e histórico, sem permissão de mutação;
- o isolamento RLS por `organization_id` é forçado nas cinco tabelas do agregado;
- o documento aceita até 250 regressoras, 100 avaliandos e 6.400 comparáveis;
- o documento canônico aceita até 64 MiB e o transporte dedicado aceita até 66 MiB;
- operações e campos desconhecidos, fórmulas livres, UUID inválido e referências cruzadas são rejeitados;
- uma repetição idêntica de `requestId` devolve o mesmo recibo; conteúdo divergente é conflito.

## Proveniência estatística e documental

```text
rascunho confirmado (revisão + hash)
  -> snapshot imutável da amostra ativa
    -> busca ou execução estatística (input hash)
      -> resultado adotado
        -> laudo e artefatos hasheados
```

O frontend envia à busca e ao cálculo somente `{ appraisalId, revision, hash }`. A API confirma que essa referência ainda é a atual antes de criar snapshot e job na mesma operação atômica. Snapshot e execução conservam `draftRevision` e `draftHash`; uma referência obsoleta produz 409 sem efeito parcial. O laudo deriva dos dados persistidos e registra a cadeia de proveniência disponível.

## Backup e restauração

O backup institucional deve incluir, na mesma janela consistente, `appraisal_drafts`, `appraisal_draft_market_elements`, `appraisal_draft_archived_market_elements`, `appraisal_draft_market_element_archive_events` e `appraisal_draft_revisions`, além de avaliações, snapshots, execuções, auditoria, laudos e objetos. Não restaure uma tabela do agregado isoladamente. Depois, valide também uma lápide/restauração.

Exemplo local (ajuste destino e segredos; proteja o arquivo gerado):

```powershell
docker compose --env-file .env.dev -f compose.yaml -f compose.dev.yaml exec -T database `
  pg_dump -U aimob -d aimob -Fc -f /tmp/aimob.dump
```

## Comandos de homologação

```powershell
bun run --filter @aimob/contracts test
bun run --filter @aimob/api test
bun run --filter @aimob/web test
bun run test:python
bun run test:postgres
bun run typecheck
bun run lint
bun run build

docker compose --env-file .env.dev -f compose.yaml -f compose.dev.yaml up -d --build
bun scripts/benchmark-draft-autosave.mjs
bun run smoke:comparative
docker compose --env-file .env.dev -f compose.yaml -f compose.dev.yaml ps
```

O benchmark cria 6.400 comparáveis e 50 variáveis na API/PostgreSQL reais. Ele grava JSON e Markdown em `output/benchmarks`, incluindo ambiente, duração, payload e heap observado pelo simulador Bun. O heap é amostrado a cada 5 ms e imediatamente antes/depois das serializações JSON; não é telemetria externa de navegador nem promete capturar o pico absoluto. A execução falha se a alteração unitária não contiver exatamente uma operação `upsert_market_elements` com um comparável ou se seu payload não for menor que a importação integral. Esses números caracterizam a máquina testada, não constituem SLA universal.

`test:postgres` é um gate deliberadamente não opcional da homologação, e desde a #329 roda em toda PR: ele provisiona o PostgreSQL migrado e executa tanto o repositório quanto o RLS diretamente sob `aimob_api`. A própria suíte consulta `current_user` e falha se a conexão restrita usar qualquer outra role. `AIMOB_TEST_POSTGRES_URL` aponta para o proprietário usado apenas na preparação e `AIMOB_TEST_API_POSTGRES_URL` para o papel restrito; o script exporta as duas, e a suíte reprova — não pula — quando elas não chegam. Ver `docs/verification/postgres-integration.md`. A suíte padrão não recolhe as integrações e não substitui esse gate.

Na quinta releitura de 2026-07-29, esse gate também passou a provar restaurações históricas sucessivas com alvo arquivado completo, restauração antes de criação, revisão historicamente arquivada, rejeição de lápide corrente com schema/ID/hash corrompido e função controlada recusando consumo sem linha ativa compatível. O benchmark integral substitui IDs e valida no inverso os 6.400 registros completos com evidências.

Na sétima releitura de 2026-07-29, a duplicação em memória passou a materializar a mesma loja arquivada derivada dos efeitos autoritativos do PostgreSQL; importação e biblioteca passaram a compartilhar `flush → refetch → restauração dedicada → hidratação → fila estrita`. Testes integrados cobrem duas importações dentro do debounce e impedem fechamento falso após falha de hidratação ou de enfileiramento.

## Matriz de evidências de segurança

| Limite | Evidência automatizada |
|---|---|
| FORCE RLS e operações cruzadas nas cinco tabelas | `draft-rls-postgres.integration.spec.ts`, executado por `test:postgres` |
| Lápide, duplicação/restauração autoritativa, ordem exata e evidência pós-compactação | `draft-postgres.integration.spec.ts`, no mesmo gate PostgreSQL |
| `DELETE` direto rejeitado e restauração controlada bem-sucedida | `draft-rls-postgres.integration.spec.ts`, no mesmo gate PostgreSQL |
| Concorrência, 50 revisões, checkpoint, restauração e rollback | `draft-postgres.integration.spec.ts`, no mesmo gate PostgreSQL |
| Revisor lê, não salva/restaura/duplica e navega até a decisão real de laudo | `appraisal-draft-flow.e2e.spec.ts`, `app.e2e.spec.ts` e `App.test.tsx` |
| Replay idempotente, mismatch e UUID em outro escopo | `appraisal-draft-flow.e2e.spec.ts` |
| Tenant, avaliação cruzada, referência obsoleta e enumeração 404 | `appraisal-draft-flow.e2e.spec.ts` |
| Campos desconhecidos e fórmula livre | `appraisal-draft-flow.e2e.spec.ts` e unidades dos contratos |
| Documento canônico acima de 64 MiB | `draft.service.spec.ts`; transporte acima de 66 MiB no E2E |

O smoke cria o dossiê, confirma e recarrega o rascunho, executa busca e regressão pela referência confirmada, adota o resultado, gera DOCX/PDF-A, submete, aprova e valida o código público. Resultado `skipped` nunca deve ser registrado como aprovação; indisponibilidade do Docker, worker, LibreOffice ou veraPDF é bloqueio explícito da homologação local.

Os healthchecks do Compose são funcionais: a API executa uma consulta ao PostgreSQL; o worker exige marcador recente do loop, conexão pelo papel restrito e presença da fila `background_jobs`; web e banco respondem por seus protocolos próprios. Processo vivo sem dependências prontas não é considerado `healthy`.
