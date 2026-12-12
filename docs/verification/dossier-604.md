# Dossiê técnico por avaliando — #604

> **Documento histórico em parte.** A [ADR 0042](../adr/0042-arquitetura-offline-tauri-sqlite.md) suspendeu a arquitetura cliente-servidor em que esta verificação rodou. Deixaram de valer as rotas HTTP, o Storage, a RLS, os papéis e a prova `dossier-smoke.mjs` em Docker. O dossiê por avaliando continua no produto, sobre `aimob-core` e SQLite.

O runtime Rust/Supabase registra solicitante, caracterização, vistoria, pressupostos, condições limitantes, diagnóstico profissional e evidências na revisão do documento. O Workbench ativo oferece a etapa **Dossiê**, os metadados de proveniência na amostra e critérios/escalas no cadastro de variáveis qualitativas.

## Contrato e evolução

- `Document` / `RuntimeDocument` acrescentam `requester`, `marketDiagnosis`, `sharedAssumptions`, `sharedLimitations` e `evidence`. Manifestações compartilhadas exigem `subjectIds` explícitos. Autoria/data são atribuídas pela sessão autenticada na confirmação, preservadas quando o conteúdo não muda e renovadas quando uma revisão altera/restaura conteúdo diferente.
- `Subject.dossier` conserva caracterização documental/física, endereço, registro/matrícula, ocupação, pressupostos, limitações e vistoria. Ausência de vistoria permanece pendência. `performed` exige data efetiva, responsável e evidências do avaliando. `not_performed` exige justificativa profissional e limitações, sem data fictícia de visita.
- `Comparable` acrescenta `collectedAt` e `dataNature` (`offer`, `transaction`, `assessment`, `other`). `source` é a fonte declarada do elemento, nunca o canal de importação. CSV e XLSX preservam esses metadados; a leitura XLSX conserva datas nativas e resultados numéricos de fórmulas.
- `Variable.scale` é o contrato compartilhado com #617: descrição, critérios, fonte e códigos/significados. Valores de representações codificadas com escala declarada precisam pertencer à escala. A ampliação do dicionário numérico/textual continua em #617; não há um segundo cadastro de escalas.
- Campos novos são opcionais nos registros anteriores; a ausência é apresentada como pendência. A migration `0002_dossier_evidence` acrescenta somente persistência de evidências, sem reescrever documentos/snapshots existentes ou modificar a baseline aplicada.

## Evidências e referências congeladas

`POST /api/v1/appraisals/{id}/evidence` recebe multipart com `metadata` (`expectedRevision`, `subjectIds`, `origin`) e `file`. Aceita PDF, PNG e JPEG de até 19 MB, com tipo compatível com o início do conteúdo, nome seguro, origem identificável e escopo explícito. O servidor calcula SHA-256 e grava bytes em Storage privado, sem sobrescrita. A referência imutável conserva organização, caso, avaliandos, revisão de criação do vínculo, nome original, autoria e origem.

O upload prepara uma referência sobre uma revisão existente. Ele não altera o documento: confirmar o rascunho vincula a evidência à nova revisão. Referências preparadas e ainda não confirmadas não podem ser baixadas pela superfície de evidências. Cada salvamento confere a referência integral contra o registro imutável e recusa adulteração ou referência de outra organização/caso/revisão. Evidências compartilhadas declaram todos os avaliandos aos quais se aplicam.

`GET /api/v1/appraisals/{id}/evidence/{evidence}/file?revision={n}&subjectId={id}` resolve a evidência exclusivamente dentro do documento confirmado daquela revisão. Confere acesso à organização, caso, avaliando, referência, tamanho e hash dos bytes; responde como anexo privado. Revisor pode consultar; somente administrador/avaliador pode anexar ou salvar. A tabela tem RLS obrigatório e permissões de leitura/inserção, sem atualização/remoção de evidências.

`GET /api/v1/appraisals/{id}/dossier?revision={n}&subjectId={id}` devolve a projeção exata do documento selado e suas pendências. Execução, adoção e montagem documental conservam as referências dessa revisão. O laudo recebe solicitante, descrição, diagnóstico, pressupostos, limitações e situação de vistoria reais ou ausências explícitas. Editar/restaurar o caso depois da execução não substitui o dossiê usado pela decisão nem modifica os bytes do laudo já gerado.

## Verificação local

Na execução de 03/10/2026, os testes focados comprovaram a preservação de proveniência CSV/XLSX (incluindo fonte em hyperlink e texto composto), rejeição de datas/naturezas inválidas, isolamento de edição entre dois avaliandos, aplicabilidade explícita, restrição de edição do revisor, transporte multipart e contratos Rust. Um teste do Workbench percorre o Histórico e confirma que a restauração substitui o documento inteiro, preservando também a ausência dos campos opcionais na revisão antiga.

A prova `scripts/runtime/dossier-smoke.mjs` usa somente dados sintéticos novos em `aimob-dossier-604`, um projeto Docker independente. Configuração:

```powershell
$env:PUBLIC_URL='http://127.0.0.1:8089'
docker compose --env-file .env.local -p aimob-dossier-604 -f compose.yaml -f infra/supabase/bootstrap-proof.yaml up -d --build --wait --wait-timeout 180
docker compose --env-file .env.local -p aimob-dossier-604 -f compose.yaml -f infra/supabase/bootstrap-proof.yaml exec -T api aimob bootstrap
$env:AIMOB_TEST_BASE_URL='http://127.0.0.1:8089'
$env:AIMOB_TEST_PROJECT='aimob-dossier-604'
bun scripts/runtime/dossier-smoke.mjs
```

Os seis grupos da prova passaram: leitura de documento anterior/pendências; upload/hash/aplicabilidade/papéis; salvamento/autoria/concorrência/referências cruzadas; download escopado/bytes; recusa de corrupção controlada do objeto sintético, com restauração; e execução/decisão/documento congelados após edição/restauração. Artefatos de teste são gravados em `output/dossier-604/` (ignorado pelo Git). O DOCX foi conferido para solicitante, caracterização, diagnóstico e vistoria da revisão congelada, sem conteúdo posterior ou solicitante genérico. O documento HTTP completo foi aceito pelo leitor Effect.

Também foram executados os gates locais `bun run test`, `bun run typecheck`, `bun run lint` e `bun run build`. Resultados finais estão no registro da execução; não são prova de homologação profissional ou de produção. GitHub Actions não foi utilizado.

A revisão em dois eixos encontrou zero violações acionáveis de padrões e dois problemas de aderência ao brief: restauração parcial de campos opcionais e perda de fonte XLSX com hyperlink. Ambos receberam testes que falharam antes da correção e passaram depois; a revisão das correções não encontrou achados acionáveis restantes. A rodada final da suíte passou com 512 testes web, além dos contratos e testes Rust. Uma tentativa intermediária usou uma biblioteca Rust em cache que não exportava o módulo novo; a reconstrução apenas dos artefatos de `aimob-runtime` resolveu a falha, sem alteração de código ou dados da aplicação.

## Limites

Este ticket entrega dossiê, persistência, edição, proveniência, referências verificáveis e sua projeção fiel na montagem. Não entrega renderer completo/memória/gráficos/anexos visuais (#607), assinatura/responsabilidade (#608), enquadramento (#605), conferência de adoção (#606), portões completos de fechamento (#609) ou qualificação profissional (#610). A ausência de pendência no dossiê não constitui aceite profissional, homologação ou claim normativo.
