# Estado da implementação do AIMOB

Data: 2026-11-21. Fonte vigente: [ADR 0042](adr/0042-arquitetura-offline-tauri-sqlite.md) (trilha [#684](https://github.com/ale-arc/aimob-privado/issues/684)). A arquitetura cliente-servidor anterior ([ADR 0040](adr/0040-reconstrucao-rust-supabase.md)) permanece preservada na branch `agents/arquitetura-execucao-congelada` para futura retomada online/multi-empresa.

| Área | Implementado na edição offline-first | Limite |
|---|---|---|
| Fundação Desktop | Aplicativo Tauri v2 (`apps/desktop`) com ponte IPC sobre `aimob-core`, `spawn_blocking` para operações pesadas, diálogos nativos Salvar/Abrir e empacotamento Windows (NSIS) | Alvo atual focado em desktop local Windows; sem auto-updater ou assinatura digital de instalador |
| Persistência e Arquivos | Banco SQLite em modo WAL (`aimob.db`) com migrações automáticas, triggers de imutabilidade e armazenamento local de anexos/laudos em `blobs/sha256/` com verificação SHA-256 na leitura | Sem sincronização remota ou replicação multi-dispositivo |
| Interface Web / IPC | `apps/web` (React 19 + Effect Schema) desacoplado via porta `AimobClient` (`TauriClient` em produção e `MemoryAimobClient` em testes), abrindo direto na bancada local com CRUD de casos, demonstração e modal **Perfil do Avaliador** | Sem login, seletor de organização, papéis ou revisão independente por segunda pessoa |
| Casos, Dossiê e Amostra | Documento tipado, variáveis, avaliandos, revisões imutáveis com concorrência otimista, histórico auditado, importação CSV/XLSX com prévia/resolução de conflitos, dossiê técnico, vistoria e evidências PDF/PNG/JPEG locais | Edições de rascunho exigem salvamento explícito para gerar nova revisão selada |
| Execução e Métodos | Execução direta e síncrona (via `spawn_blocking`) em `aimob-core` para regressão OLS, busca controlada de modelos e tratamento por fatores, com compilação de snapshot congelado e selamento de hashes na persistência e leitura | Fatores ainda usam configuração JSON na interface; métodos financeiros adicionais (custo, evolutivo, renda, involutivo, servidão) seguem restritos ao núcleo do motor sem jornada completa na UI |
| Regressão e Inferência | OLS, transformações, Student t, IC da média e intervalo de predição distintos, HC0–HC3, VIF, Cook, alavancagem, normalidade, Breusch–Pagan e projeções com identidade; equivalência numérica qualificada pela campanha de referência (`scripts/runtime/reference-campaign.test.mjs`) | White e teste F global robusto não executados; autocorrelação e comparações inconclusivas requerem conferência manual; retransformação apenas `inverse_function`; não há homologação nem claim normativo |
| Enquadramento, Decisão e Laudo | Registro imutável de enquadramento profissional (Tabelas 1/2 e itens 9.2.1.1) separado do grau candidato, adoção decimal de valor (`rust_decimal`) pré-preenchida pelo perfil local e geração determinística de DOCX nativo em Rust (`aimob-engine`) com validação OPC, **Abrir no sistema** e **Salvar como** | Sem conversão PDF/A-2b (Gotenberg/veraPDF adiados para a trilha online) e sem assinatura digital ICP-Brasil |
| Backup e Restauração | Exportação atômica de pacote ZIP com snapshot consistente via `VACUUM INTO`, todos os blobs referenciados e `manifest.json` SHA-256; restauração fail-closed com verificação integral de manifesto, hashes, integridade SQLite e criação automática de backup de segurança em `backups/` | Portabilidade manual via arquivo `.zip`; sincronização automática em nuvem e importação multi-empresa ficam para etapa futura |

## Costuras preservadas para retorno online / multi-empresa

1. **`crates/aimob-engine`**: biblioteca pura, livre de SQLite, sistema de arquivos ou IPC.
2. **`crates/aimob-core`**: regras de domínio, cálculo, enquadramento, adoção e montagem de laudo isoladas atrás das traits `AppraisalStore` e `BlobStore`.
3. **`apps/web`**: comunicando exclusivamente pela interface `AimobClient`, pronta para receber um adaptador HTTP/Supabase sem refazer a bancada.
4. **Identidade e Backup**: UUIDs estáveis, snapshots congelados, hashes canônicos SHA-256 e manifesto de backup portável reutilizáveis em futura importação para organização online.

Validações e referências: [ADR 0042](adr/0042-arquitetura-offline-tauri-sqlite.md), [campanha de referências](verification/reference-campaign.md) e suíte ponta a ponta em `apps/desktop/src-tauri/tests/desktop_ipc_integration.rs` e `crates/aimob-core/tests/backup_integration.rs`.
