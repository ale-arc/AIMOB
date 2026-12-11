# ADR 0042: reformulação offline-first com Tauri v2, aimob-core e SQLite

- Status: Accepted
- Data: 2026-11-21
- Branch: `reformulacao-offline`
- Mapa: [#684](https://github.com/ale-arc/aimob-privado/issues/684)

## Contexto e conflito com a ADR 0040

A [ADR 0040](0040-reconstrucao-rust-supabase.md) adotou uma topologia cliente-servidor para execução em Docker Compose com 9 containers (PostgreSQL 17/PostGIS, Supabase Auth/GoTrue, PostgREST, Storage, Mailpit, Gotenberg/LibreOffice, veraPDF, Nginx, API Axum e worker separado), além de multi-empresa com RLS, papéis e revisão documental por segunda pessoa.

O objetivo atual do produto é entregar primeiro um software desktop **offline-first** simples, autônomo e com instalação local direta no Windows, sem dependência de Docker, rede, autenticação remota ou administração multi-tenant — retomando o modo online e multi-empresa em etapa futura sem precisar reescrever o motor ou a interface.

Esta decisão **suspende e adia temporariamente** a topologia de infraestrutura, autenticação, fila em PostgreSQL, multi-tenancy e conversão PDF/A da [ADR 0040](0040-reconstrucao-rust-supabase.md) na branch `reformulacao-offline`. A branch anterior (`agents/arquitetura-execucao-congelada`) permanece preservada intacta no repositório como referência para essa futura retomada.

## Decisão arquitetural

```mermaid
flowchart LR
  UI["React + TypeScript (apps/web)"] -->|"AimobClient (interface)"| IPC["Tauri v2 IPC (apps/desktop)"]
  IPC --> CORE["crates/aimob-core (domínio, casos, importação, enquadramento, laudos)"]
  CORE --> ENG["crates/aimob-engine (cálculo puro + DOCX nativo)"]
  CORE --> REPO["Traits: AppraisalStore / BlobStore"]
  REPO --> SQLITE["SQLite local (WAL) + blobs SHA-256 em disco"]
```

1. **Shell Desktop (`apps/desktop`) em Tauri v2**:
   - Usa WebView2 nativo do Windows e invoca comandos IPC diretamente sobre o núcleo Rust no mesmo processo, com operações pesadas em `spawn_blocking`.
2. **Persistência local simples (`crates/aimob-core`)**:
   - Banco único **SQLite** em modo WAL (`aimob.db`) com migrações automáticas na abertura do aplicativo.
   - Anexos e laudos gerados armazenados em disco sob diretório do aplicativo endereçados por SHA-256.
   - Perfil local único do avaliador/escritório (nome e registro profissional CREA/CAU) para preenchimento documental, sem login, papéis ou RLS multi-empresa.
3. **Geração documental nativa**:
   - Mantém a montagem e geração determinística de **DOCX** nativa em Rust já existente em `crates/aimob-engine`, dispensando Gotenberg/LibreOffice e veraPDF obrigatórios nesta fase.

## Costuras preservadas para o retorno online e multi-empresa

Para garantir que a volta ao modo online/multi-empresa ocorra por extensão, sem reescrita do produto:

1. **`crates/aimob-engine` permanece 100% puro**: sem banco de dados, rede, sistema de arquivos ou interface.
2. **`crates/aimob-core` isola persistência por traits (`AppraisalStore`, `BlobStore`)**: regras de documento, importação, compilação de métodos, enquadramento, adoção e montagem de laudo não dependem diretamente de SQLite nem de Tauri.
3. **`apps/web` consome apenas a interface `AimobClient`**: hoje plugada a `TauriClient` via IPC; no futuro, basta implementar um `HttpAimobClient` e adicionar a camada de sessão/organização.
4. **Identidade e integridade compatíveis**: registros em SQLite preservam UUIDs, revisões imutáveis, snapshots congelados e hashes canônicos SHA-256 (`canonical_hash`) para facilitar exportação, backup e futura sincronização em servidor.

## Invariantes preservadas de `CONTEXT.md`

Continuam válidas e obrigatórias no modo offline:
- Valores numéricos legitimamente não computáveis trafegam como `null` com motivo explícito em diagnóstico — zero nunca representa ausência;
- Valores financeiros/adotados usam strings decimais e `rust_decimal`;
- Enquadramento calculado é sempre candidato e separado do julgamento profissional registrado;
- Execuções concluídas, decisões e laudos são imutáveis e verificados por hash SHA-256 na leitura;
- GitHub Actions permanece desabilitado; todas as validações (`bun run verify:local`, `cargo test`, `cargo clippy`) são executadas localmente.
