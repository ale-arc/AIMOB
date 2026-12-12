# Importação consciente da amostra — #614

> **Documento histórico em parte.** A [ADR 0042](../adr/0042-arquitetura-offline-tauri-sqlite.md) suspendeu a arquitetura cliente-servidor em que esta verificação rodou. Deixaram de valer as rotas HTTP, a autenticação, a RLS e a prova `sample-import-smoke.mjs` em Docker. A importação com prévia e confirmação continua no produto, sobre `aimob-core` e SQLite.

Data: 2026-10-03. Base: `04eaf9d1a71fdab067b4563dc17355322010160a`.

O fluxo ativo prepara a importação no Rust antes de modificar a avaliação. A interface apresenta a amostra proposta, dados por linha, IDs novos/alterados, remoções da revisão, estados e justificativas locais e importados. CSV e XLSX usam a mesma preparação; o navegador somente converte as células XLSX em CSV, preservando fontes, datas e resultados de fórmulas já presentes no arquivo.

## Contrato e decisões

- `POST /api/v1/appraisals/{id}/sample-import/preview`: recebe revisão esperada, CSV, modo `merge`/`replace`, mapeamento, decisões e justificativa da importação. Não grava amostra, revisão ou auditoria.
- `POST /api/v1/appraisals/{id}/sample-import/confirm`: recebe os mesmos dados e o hash da prévia. Grava documento, revisão, hash e auditoria na mesma transação, sob concorrência otimista, autenticação e RLS existentes.
- O mapeamento declara coluna de ID, coluna de estado, coluna de justificativa original e codificação. `canonical` aceita `active`/`false` e `excluded`/`true`; `asterisk` aceita `*` como excluído e célula vazia como ativo. Um estado desconhecido aparece com sua linha e bloqueia confirmação.
- Sem coluna de estado, IDs existentes conservam estado/justificativa locais; IDs novos entram ativos. Cabeçalhos reconhecidos de estado exigem configurar o mapeamento, evitando ignorá-los silenciosamente. IDs vazios/repetidos, colunas obrigatórias ausentes e metadados inválidos são recusados.
- Conflitos exigem decisão explícita `local` ou `incoming` e justificativa. `local` preserva estado e justificativa existentes, permitindo atualizar os valores importados. Em substituição, IDs ausentes são listados como removidos da nova revisão; revisões anteriores continuam preservadas.
- Exclusão importada sem motivo original exige decisão e justificativa de transcrição/reprodução. O texto persistido declara `Justificativa original indisponível`; a auditoria também lista os IDs nessa condição. Não se atribui uma razão profissional ao avaliador anterior.
- O hash vincula documento-base, entrada/mapeamento, decisões ordenadas por ID e justificativa da importação. Alterar qualquer parte exige outra prévia. Rust resolve os mesmos registros na prévia e na confirmação e devolve contagens, IDs alterados, `canConfirm` e `blockingIssues`; a interface não replica limites profissionais de justificativa.

Não foi necessária migration: amostra permanece no documento JSON versionado, revisões e eventos usam as tabelas existentes. Nenhuma execução ou snapshot anterior é reescrito.

## Evidência executada

O teste Rust usa a [amostra de referência](../../test/fixtures/amostra-referencia-30.json): 30 preservados, 28 ativos, exclusões `A-07` e `A-16`. Cobre também reimportação após exclusão local, motivo original fornecido/ausente/inadequado, estados inválidos, duplicidade, vírgula decimal, fonte multilinha, mescla/substituição, decisões adulteradas e bloqueios de justificativa Unicode/texto composto.

Testes da interface verificam preparação e cancelamento sem alteração da amostra, decisões pendentes, atualização obrigatória da prévia e confirmação pela API Effect com revisão/hash visíveis.

`bun scripts/runtime/sample-import-smoke.mjs` passou contra API Rust, worker e Supabase Auth/PostgreSQL locais. Verificou cinco grupos de comportamento: prévia/cancelamento, autorização/organizações/hash, estado desconhecido por linha, confirmação 30/28 com autoria e reimportação com justificativas locais/história/snapshot/resultado intactos. Inclui recusa de decisões modificadas após a prévia e revisão antiga.

Evidência local: `output/sample-import-proof/evidence.json`. Caso: `77c6a133-2be0-408a-9020-42e4e4daac3e`, revisão 4, hash `14db55c938a7263067f1b267593a5337598e82bec29f96c8dc5082ec7350344c`. Execução preservada: `6b245c02-18ad-476a-82f8-1f533cc0ee7d`, snapshot `067d722147db87ae6d15ee0cc7e5c465c6f37420ca261ee0b35fc5da0825ed10`.

No navegador real, CSV carregado pelo seletor de arquivo mostrou prévia 28/30, decisões pendentes para 7/16 e confirmação bloqueada. Cancelamento conservou revisão 1 e amostra vazia; confirmação após transcrição explícita produziu revisão 2 e 28 ativos/30 preservados.

## Gates e revisão

O checkout compartilhado recebeu alterações simultâneas da #615. A primeira suíte completa parou na expectativa `2011.v4` diante do perfil `2011.v5`; o lint encontrou formatação nessa frente. Esses arquivos foram preservados.

Para verificar somente a #614, uma candidata temporária reproduziu a base acima com apenas o patch desta issue, dependências pelo lockfile e índice Git próprio para a campanha enumerar fontes. Nela, `bun run test` passou: 63 testes Rust, 9 da campanha, 301 de contratos e 514 da interface, total 887, sem falhas. `bun run typecheck`, `bun run lint` e `bun run build` passaram. Logs locais em `.tmp/issue-614-*-isolated.log`.

Tipagem e build também foram executados no checkout compartilhado, e API/interface foram reconstruídas no Docker local. O build web mantém o aviso de tamanho dos chunks já existente. Esta prova não autoriza publicação, produção ou aprovação normativa.

Revisão paralela de padrões e spec, restrita à #614: os achados iniciais sobre hash das decisões, regra duplicada no frontend e limite do texto composto foram corrigidos e rechecados; nenhum achado pendente nesses dois eixos.
