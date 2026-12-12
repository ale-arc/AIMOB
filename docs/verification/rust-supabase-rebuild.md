# Evidência da reconstrução Rust + Supabase + Effect

> **Documento histórico em parte.** A [ADR 0042](../adr/0042-arquitetura-offline-tauri-sqlite.md) suspendeu a arquitetura cliente-servidor em que esta verificação rodou. Deixaram de valer `aimob-runtime`, API, worker, Supabase, Docker e a conversão por Gotenberg e veraPDF. O crate `aimob-engine` continua na `main`.

Verificação local em 2026-10-03. Branch: `agents/rebuild-rust-supabase`; predecessor: `b121901b8706c1d01017f8896440a023c5e77253`. A coleta inicial ocorreu antes da publicação no GitHub, sem implantação externa.

Na preparação do push/PR/merge solicitados pelo usuário, a reconstrução `f0fb824c` foi conciliada com `origin/main` em `8f7b6baa`. Os documentos e registros históricos da migração incremental foram preservados; executáveis, scripts e migrations substituídos pela instalação nova permaneceram retirados conforme a ADR 0040. O código ativo da API, worker, motor, interface, contratos, lockfiles e composição permaneceu igual ao validado. Testes (842), tipagem, lint e build foram executados novamente com exit 0; logs em `output/publish-*.log`.

## Arquitetura entregue

Dois crates: `aimob-engine` concentra cálculo puro e DOCX; `aimob-runtime` reúne aplicação, API Axum, SQLx, worker, migrador e bootstrap em um binário com comandos separados. Supabase self-hosted fornece PostgreSQL/PostGIS, Auth e Storage privado. A fila permanece no PostgreSQL. Nginx, Gotenberg/LibreOffice, veraPDF e Mailpit são auxiliares. React/TypeScript usa Effect 4.0.0 e Effect Schema no transporte ativo.

NestJS, Python, Keycloak, migrations antigas e protocolos operacionais de shadow/cutover foram retirados. O novo schema é `infra/database/fresh/0001_foundation.sql`. As referências de domínio, perfis normativos, casos dourados e componentes web reutilizáveis permanecem, sem transferência automática de claims ou homologações.

## Ambiente e imagens

- Docker Desktop do Windows, contexto `desktop-linux`, engine 29.6.2, containers Linux.
- Bun local 1.4.2; imagens de frontend usam Bun 1.4.0 conforme o repositório.
- Rust/Cargo 1.97.0.
- Banco `supabase/postgres:17.6.1.136`; Auth `supabase/gotrue:v2.196.0`; PostgREST `v14.17`; Storage `v1.74.0`.
- Gotenberg 8.17.3; veraPDF CLI 1.28.2, executado no worker com Java.
- API image ID: `sha256:2584aa5d5d1abb6eb6f20db912e8a7a44d0a4edb19ab60888496158743984b68`.
- Worker image ID: `sha256:8b03a003f11722930c0c424ce5520bad9e5199106f712af15fdf3a02250958c4`.
- Web image ID: `sha256:04a78d01de4a7657e91055dd3ad63ae5a8314bfd9c4a5e6b4a23009737b34137`.

## Gates executados

| Comando | Resultado |
|---|---|
| `bun run test` | 42 testes Rust, 297 contratos TypeScript e 503 testes web: 842 passaram, nenhum falhou ou foi ignorado nas suítes Rust |
| `bun run typecheck` | Contratos e web TypeScript; Cargo check de todos os targets: exit 0 |
| `bun run lint` | ESLint, Cargo fmt e Clippy com warnings como erros: exit 0 |
| `bun run build` | Contratos, web Vite e workspace Rust release: exit 0 |
| Docker build API/worker/migrations/web | Imagens construídas e usadas na composição |
| Instalação vazia | Projeto `aimob-bootstrap-proof`, volumes novos, bootstrap e 14 verificações integradas; exit 0; recursos temporários removidos |

Os testes incluem biblioteca e componentes reaproveitados, além dos contratos da reconstrução; não são 842 testes exclusivos do produto novo. Os logs locais ficam em `output/local-*.log`. O build web avisa sobre chunks maiores que 500 kB: frontend inicial e ExcelJS precisam de otimização posterior.

Duas verificações antigas de importação eram sensíveis a tempo: a de importações sequenciais exigia exatamente uma gravação, embora uma segunda gravação de autosave pudesse ser válida; agora exige a primeira gravação e mantém a prova de que ela precede a terceira consulta de arquivos. A importação XLSX ganhou espera limitada de cinco segundos para I/O real. A rodada final passou completa.

## Fluxo integrado real

`scripts/runtime/smoke.mjs` usa HTTP, Supabase Auth, PostgreSQL e worker Docker, sem adapters em memória. As 14 verificações cobrem:

1. Health Rust e exigência de autenticação.
2. Login real de avaliador e revisor no Supabase Auth.
3. Organizações, vínculos e proteção do último administrador.
4. Caso persistente com amostra e dois avaliandos.
5. Isolamento HTTP, consulta SQL direta com RLS e restrição do papel revisor.
6. Worker, idempotência, OLS, intervalo de confiança da média e identidade por avaliando.
7. Concorrência otimista, snapshot congelado e recusa de alteração de resultado terminal.
8. Busca de modelos no Rust.
9. Fatores aditivos na fila real, com identidade do avaliando.
10. Cancelamento persistido durante indisponibilidade deliberada do worker.
11. DOCX Rust, conversão Gotenberg e validação verdadeira de PDF/A-2b no veraPDF.
12. Storage privado, download com SHA-256 e documento originado do snapshot da execução.
13. Recusa de autorrevisão, aprovação por revisor independente e verificação pública somente após aprovação.
14. Auditoria e papéis SQL sem superusuário/BYPASSRLS.

O caso OLS independente usa X = 1, 2, 3, 4, 5 e Y = 2, 4, 5, 4, 5: intercepto 2,2, inclinação 0,6, estimativas 4 e 4,6 para os dois avaliandos e limite inferior do IC 80% da média igual a 3,3449022585 no primeiro. Os testes também verificam inferência robusta HC0–HC3 contra matrizes independentes. Grau global automático permanece ausente.

A prova vazia roda na porta 8089 e remove somente seus próprios volumes. A primeira tentativa expôs um healthcheck que aceitava o servidor temporário de inicialização; a correção exige conexão TCP e existência do papel final do worker antes de liberar dependências. A execução posterior passou integralmente. Os serviços contínuos usam restart `unless-stopped`; o migrador permanece one-shot.

Os recibos JSON e arquivos DOCX/PDF de teste ficam em `output/rebuild-smoke/` e `output/bootstrap-proof/`; seus hashes vinculam o PDF e o XML de validação. Os volumes principais permanecem persistentes.

## Interface e renderização

A interface Docker foi exercitada no navegador: sessão restaurada, seleção de organização/caso, recuperação de decisão e laudo aprovado, criação de avaliação demonstrativa e regressão até resultado concluído pelo worker. Effect Schema validou as respostas reais. O navegador não apresentou erros de console durante essa inspeção.

Os seis testes da camada Effect verificam contexto de organização/token, ausência de sessão antes da rede, conflito HTTP sem repetição de gravação, distinção entre rede e JSON inválido, recusa de UUID/número não finito e interrupção do fetch pelo AbortSignal do chamador. Downloads têm aquisição/liberação do object URL com escopo Effect.

O resultado foi inspecionado em desktop e mobile; na inspeção móvel, viewport e largura do documento eram ambos 375 px. Capturas: `output/rebuild-smoke/workbench.png` e `workbench-mobile.png`. O PDF real foi renderizado por Poppler e inspecionado visualmente: uma página A4 legível, sem cortes, com limitações e referências de integridade. O template foi corrigido para não declarar um laudo “completo”.

## Limites

Esta evidência comprova a fundação e o fluxo descrito em ambiente local, sem homologação profissional ou produção. O template documental é inicial e não contém memória analítica completa. White, demais capacidades analíticas pendentes, métodos financeiros com interface, jornada institucional de identidade e governança de claims ainda exigem implementação/qualificação. Credenciais profissionais são declaradas. Nenhum resultado anterior qualifica automaticamente este motor.

Estado detalhado: [IMPLEMENTATION_STATUS](../IMPLEMENTATION_STATUS.md). Decisão: [ADR 0040](../adr/0040-reconstrucao-rust-supabase.md). Operação: [README](../../README.md).
