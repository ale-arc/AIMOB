# Cobertura e truncamento da busca — #615

> **Documento histórico em parte.** A [ADR 0042](../adr/0042-arquitetura-offline-tauri-sqlite.md) suspendeu a arquitetura cliente-servidor em que esta verificação rodou. Deixaram de valer a API, o worker, o isolamento por organização e a prova `search-coverage-smoke.mjs` em Docker. A cobertura e o aviso de truncamento da busca continuam no produto.

Data: 2026-10-03. Base: `c7b5afcac2396b5c9faeaafa7608fae7e70f464f`.

O motor já publicava orçamento, combinações possíveis/examinadas/aceitas, descartes e truncamento. A interface ativa agora transcreve esses campos e mostra aviso inequívoco de busca parcial. A ordenação aplica-se ao conjunto aceito e examinado, sem promessa de melhor modelo global ou aprovação normativa.

`search_configuration` registra, no próprio resultado, Y, variáveis candidatas em sua ordem declarada, transformações efetivas por variável, máximo efetivo de regressoras, limite de candidatos na mesa, observações, sinais esperados e orçamento por escala de Y. É opcional na leitura de resultados históricos; ausência é declarada e nunca preenchida com o rascunho atual. Não há migration ou reescrita de resultados anteriores.

Cada combinação tentada consome orçamento, inclusive quando descartada por domínio. A rubrica existente de singularidade também inclui insuficiência de graus de liberdade e cálculo numérico indisponível. A mesa distingue o total aceito do limite de resultados apresentados. O critério publicado (`aicc` ou `aicc_original_scale`) governa rótulo e valor exibido; F e R² ajustado são rotulados como apoio estatístico. O navegador não calcula combinatória, estatísticas ou contadores.

Escolha em busca parcial pede justificativa e prepara a revisão com a identificação da busca e a limitação de cobertura. Essa revisão pode ser confirmada mesmo quando o candidato já coincide com a configuração atual. A justificativa fica na revisão/auditoria existentes; a proveniência profissional completa de candidato → busca → ajuste permanece escopo da #616.

## Provas executadas

- Amostra de referência de 30 registros: 124 possíveis, 100 examinadas, `truncated=true`, 28 observações; orçamento 124 no contrato do motor examina todas as 124 sem truncamento.
- Contratos Rust distinguem domínio inválido, singularidade e sinal esperado; Effect preserva o resultado histórico sem campo novo e decodifica a configuração tipada.
- Interface cobre parcial, completa, vazia, histórica e critério corrigido. Um teste Workbench → PUT reproduziu a seleção sem alteração do documento: falhou antes da correção e passou depois, comprovando justificativa registrável e encerramento da pendência após salvar.
- `bun scripts/runtime/search-coverage-smoke.mjs` passou contra Rust/Supabase Auth/PostgreSQL e worker reais: 100/124, configuração congelada, reabertura/listagem após mudar o rascunho sem alterar resultado/hash/snapshot, busca completa 4/4, busca vazia com quatro descartes e acesso recusado em outra organização.
- Navegador real reabriu a busca da revisão 1 sobre um rascunho já na revisão 2 e mostrou 100/124, aviso de busca incompleta e configuração da execução antiga.

Evidência local: `output/search-coverage-proof/evidence.json`. Caso `e5d3831a-8a8a-48af-b14b-37f0f818292f`; busca parcial `df7ada64-1ae8-4f73-9e53-65708c3127b3`; resultado `ae0938bcc5c0e6d9859a4ad7e1570195d3beb3015f9be774589880f51a866eff`; snapshot `016a5c094de34479819e3a9cba10d875b6d3b382770a01d1ee8ad0b72cd5ac85`.

## Gates e revisão

`bun run test` passou com 903 testes: 73 Rust, 9 da campanha de referências, 302 de contratos e 519 da interface. `bun run typecheck`, `bun run lint` e `bun run build` passaram. Logs locais: `.tmp/issue-615-test.log`, `.tmp/issue-615-typecheck.log`, `.tmp/issue-615-lint.log` e `.tmp/issue-615-build.log`.

API, worker e interface foram reconstruídos no Docker local preservando volumes. O build web conserva o aviso existente sobre tamanho de chunks. GitHub Actions não foi executado ou configurado. Nenhuma prova técnica concede homologação, aprovação normativa ou autorização produtiva.

Revisões independentes de padrões e spec identificaram a justificativa não registrável quando a configuração coincidisse com o rascunho; o caso foi corrigido e rechecado. Os rótulos de transformação foram centralizados em um módulo de apresentação. Nenhum achado pendente nesses eixos.
