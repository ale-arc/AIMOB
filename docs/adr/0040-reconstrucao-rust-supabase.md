# ADR 0040: reconstrução em Rust e Supabase self-hosted

- Status: Accepted; topologia, autenticação, fila em PostgreSQL, multi-tenancy e conversão PDF/A suspensas pela [ADR 0042](0042-arquitetura-offline-tauri-sqlite.md)
- Data: 2026-10-03
- Autorização: o usuário dispensou dados e compatibilidade anteriores, autorizou reconstrução agressiva e pediu execução no Docker Desktop do Windows.

O AIMOB ainda não funciona como produto operacional; manter mecanismos de migração incremental impunha complexidade sem benefício para os dados. Adotamos instalação nova, baseline SQL nova, motor e aplicação Rust, Supabase self-hosted para PostgreSQL/PostGIS, Auth e Storage e React/TypeScript na interface. Reaproveitamos regras e casos dourados com validação independente, corrigindo erros conhecidos em vez de reproduzi-los.

Esta decisão substitui a estratégia incremental das ADRs 0032, 0033, 0035, 0037, 0038 e 0039: não há shadow, transição de autoridade, equivalência histórica, cápsula de rollback ou importação do banco antigo. Substitui também a topologia de executáveis das ADRs 0034 e 0039: dois crates, biblioteca pura e um binário com comandos API/worker/migrate/bootstrap, executado em processos separados. Conserva os princípios de módulos e domínio da ADR 0005 e a fronteira documental com Gotenberg/veraPDF da ADR 0036.

A alternativa era continuar a migração por ondas mantendo NestJS, Python e protocolos de compatibilidade. A reconstrução reduz linguagens próprias do servidor e a superfície de operação, mas aceita perder funcionalidades ainda não reimplementadas. Nenhuma evidência antiga implica homologação da versão nova.

API e worker acessam SQL com papéis restritos e RLS; o navegador não escreve no schema de negócio por PostgREST. A fila reside no PostgreSQL. Somente os serviços Supabase necessários são iniciados; React/Bun, Nginx, conversão documental e SMTP permanecem auxiliares.

O usuário também determinou a adoção de Effect no TypeScript remanescente. O frontend novo usa Effect 4 e Effect Schema para contratos, sessão, transporte HTTP, erros e recursos interrompíveis. React/TanStack recebem Promises na borda; o Effect não cria um segundo backend ou duplica regras de domínio Rust.

A dispensa dos dados antigos não autoriza destruir os dados criados pela nova versão. Os volumes da aplicação nova são persistentes; provas de instalação vazia usam projeto Docker descartável separado. Publicação, produção e homologação permanecem fora da autorização desta execução.
