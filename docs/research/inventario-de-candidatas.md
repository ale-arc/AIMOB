# Inventário de candidatas a melhoria do AIMOB

- Data: 2026-12-11.
- Ticket: [#5](https://github.com/ale-arc/AIMOB/issues/5), filho do mapa [#4](https://github.com/ale-arc/AIMOB/issues/4).
- Base inspecionada: `origin/main` em `2e3ffb18`.
- Fontes: coluna "Limite" de [`docs/IMPLEMENTATION_STATUS.md`](../IMPLEMENTATION_STATUS.md), consequências e pendências declaradas em [`docs/adr/`](../adr/), código de `apps/` e `crates/`, [`docs/verification/`](../verification/) e os itens abertos do GitHub. O PR #2 (CI do GitHub Actions) fica fora, como pede o ticket.
- Escopo: este documento só lista e estima. Não escolhe nem ordena as dez: isso cabe aos tickets #7 (critérios) e #8 (escolha).

## Como ler

- **Tipo**: *produto* muda o trabalho do avaliador na bancada (jornada, UI, laudo). *Engenharia* muda o trabalho de quem mantém, publica ou opera o código.
- **Esforço**: P cabe numa sessão e num pacote só. M atravessa duas ou três camadas (por exemplo núcleo, IPC e web) ou mexe num contrato versionado. G pede contrato novo, migração SQLite, versão de montagem ou perfil normativo novo, ou depende de uma decisão de domínio que ainda não existe.
- **Contratos** usa os nomes do [mapa do repositório](../../AGENTS.md): `aimob-engine`, `aimob-core`, `apps/desktop` (IPC), `apps/web`, `packages/contracts`, `protocols/ipc/0.1.0/wire-fixtures.json`, `MIGRATIONS` (`crates/aimob-core/src/sqlite/migrations.rs`, hoje na v7), `ASSEMBLY_VERSION` (`crates/aimob-core/src/reports.rs`, hoje 7) e `normative/profiles`.
- As quatro candidatas de distribuição e documento (auto-updater, assinatura do instalador, PDF/A-2b e ICP-Brasil) trazem "ver ticket de viabilidade" ([#6](https://github.com/ale-arc/AIMOB/issues/6)) no lugar do esforço.

## Achado transversal: a coluna "Limite" está desatualizada

Parte do que o status chama de limite já foi resolvida no código. Quem triar pela coluna sem conferir vai propor trabalho feito:

| O status diz | O código mostra |
|---|---|
| "sem auto-updater" | `apps/desktop/src-tauri/src/updates.rs` (#745) implementa canal, preferência, verificação e instalação com `tauri-plugin-updater`; `apps/web/src/runtime/UpdateDialog.tsx` é a UI. Falta o canal publicado: o build só procura atualização quando `AIMOB_UPDATER_PUBKEY` e `AIMOB_UPDATER_ENDPOINT` existem. |
| "sem assinatura digital de instalador" | `scripts/release/windows.mjs` já assina com `signtool` (impressão digital ou `.pfx`) e recusa build sem certificado, salvo `--unsigned`. Falta o certificado. |
| "White e teste F global robusto não executados" | `crates/aimob-engine/src/linear/diagnostics.rs:344` executa `white_lm`, e `linear/robust.rs:109` executa `wald_f`. |
| "Fatores ainda usam configuração JSON na interface" | A entrada dos fatores é formulário (`FactorPreparation.tsx`, `FactorSources.tsx`, `FactorSampleJudgments.tsx`). Só a **saída** ainda é JSON cru: `FactorHomogenization.tsx:260`, `FactorSanitationPreview.tsx:135` e `FramingPanel.tsx:89` usam `<pre className="runtime-json">`. |
| "Sem conversão PDF/A-2b" | Continua verdade, mas o laudo já tem PDF derivado por conversor local ([ADR 0044](../adr/0044-pdf-do-laudo-por-conversor-local.md)), que o status não menciona. |

Esse achado vira a candidata E1.

## Resumo

| # | Candidata | Tipo | Esforço |
|---|---|---|---|
| P1 | Resultados de fatores e enquadramento em tabela, não em JSON cru | produto | M |
| P2 | Jornada dos métodos financeiros na bancada | produto | G |
| P3 | Teste inferencial de autocorrelação residual | produto | M |
| P4 | Retransformação além da função inversa (smearing e correção heterocedástica) | produto | M |
| P5 | Backup local periódico ou lembrete de backup | produto | M |
| P6 | Incidente de integridade por item em vez de recusar a lista inteira | produto | M |
| P7 | Menos atrito na confirmação de revisão do rascunho | produto | M |
| P8 | Envoltório do suporte multivariado além de 3 dimensões e 150 pontos | produto | G |
| P9 | Conclusão profissional na vertical de fatores (revisão, adoção e assinatura da memória) | produto | G |
| P10 | Revisão por segunda pessoa no modo offline | produto | G |
| P11 | Laudo em PDF/A-2b validado | produto | ver ticket de viabilidade |
| P12 | Assinatura digital ICP-Brasil do laudo | produto | ver ticket de viabilidade |
| E1 | Reescrever `docs/IMPLEMENTATION_STATUS.md` a partir do código | engenharia | P |
| E2 | Marcar como históricos os documentos da arquitetura congelada | engenharia | P |
| E3 | Canal de atualização publicado (auto-updater) | engenharia/operação | ver ticket de viabilidade |
| E4 | Instalador assinado | engenharia/operação | ver ticket de viabilidade |
| E5 | Teste de contrato do cliente em memória exaustivo | engenharia | P |
| E6 | Smoke e2e no gate local sem provisionamento manual | engenharia | M |
| E7 | Campanha de referência para os diagnósticos ainda não qualificados | engenharia | M |
| E8 | Coleta de temporários abandonados e varredura mais estreita | engenharia | P |
| E9 | Sair do Bun canary para a 1.5 estável | engenharia | P |
| E10 | Modelos de issue e de PR (PR #3) | engenharia | P |

São 12 de produto e 10 de engenharia. Quatro dependem do #6.

## Candidatas de produto

### P1. Resultados de fatores e enquadramento em tabela, não em JSON cru

- **O que muda**: o avaliador lê a homogeneização, a prévia de saneamento e a comparação clássica × robusta do enquadramento como tabela com rótulos em português, em vez de um bloco JSON.
- **Origem**: status, linha "Execução e Métodos" ("Fatores ainda usam configuração JSON na interface"), que hoje só vale para a saída; `apps/web/src/runtime/FactorHomogenization.tsx:260`, `FactorSanitationPreview.tsx:135` e `FramingPanel.tsx:89` (comparação robusta dentro de `<details>`); [`method-results-deepening.md`](../verification/method-results-deepening.md), seção Limites ("A interface de fatores continua exibindo JSON").
- **Esforço**: M. São três painéis, cada um com formato próprio. O resultado já é tipado no núcleo, então o trabalho é de apresentação e de testes de UI. Não muda dado nem contrato.
- **Toca**: `apps/web` apenas. Sem IPC, migração ou perfil.

### P2. Jornada dos métodos financeiros na bancada

- **O que muda**: o avaliador consegue avaliar pelos métodos de custo, evolutivo, renda (capitalização direta e fluxo de caixa descontado), involutivo e servidão, hoje inalcançáveis pela UI.
- **Origem**: status, linha "Execução e Métodos" ("métodos financeiros adicionais [...] seguem restritos ao núcleo do motor sem jornada completa na UI"). `crates/aimob-engine/src/financial.rs` implementa os seis métodos em `execute`, mas o único consumidor é `crates/aimob-engine/tests/financial_contract.rs`. Nem `aimob-core` nem o IPC os chamam.
- **Esforço**: G. Cada método precisa de documento de entrada no caso, execução persistida (ADR 0023 prevê reaproveitar o seam de execução), decisão, seção de laudo e regras de perfil. Sem perfil, o enquadramento desses métodos não tem fonte. Dá para fatiar por método, e o evolutivo é o menor.
- **Toca**: `aimob-core` (domínio e serviço), `apps/desktop` (comandos novos), `protocols/ipc` (fixtures), `apps/web`, provável migração SQLite, `ASSEMBLY_VERSION` (seção nova no laudo) e `normative/profiles` (identidade nova ou perfil de outra parte da NBR 14653).

### P3. Teste inferencial de autocorrelação residual

- **O que muda**: o avaliador deixa de fazer à mão a conferência de autocorrelação que o motor hoje só descreve.
- **Origem**: status, linha "Regressão e Inferência" ("autocorrelação [...] requer conferência manual"); `crates/aimob-engine/src/linear/diagnostics.rs:139-146` publica Durbin–Watson como `durbin_watson_descriptive`, com `p_value: null`, `inferential_execution_status: "skipped"` e `status: "manual"`; [`framing-605.md`](../verification/framing-605.md) ("Não há teste inferencial de autocorrelação executado"). O perfil `NBR14653-2-2011.v5` já tem `autocorrelation_procedure`.
- **Esforço**: M. O motor já ordena os resíduos pelos ajustados (A.2.1.4). Falta escolher o teste e a distribuição de referência, registrar a proveniência na política estatística e incluir o caso na campanha de referência.
- **Toca**: `aimob-engine` (diagnóstico), política estatística e contrato de assurance (versão nova, como fez o [ADR 0025](../adr/0025-estimador-robusto-de-referencia-na-politica-estatistica.md)), `scripts/runtime/reference-*`, `apps/web` (`InferenceDiagnostics`). Provavelmente sem migração.

### P4. Retransformação além da função inversa

- **O que muda**: com Y transformado, o avaliador obtém a estimativa na escala original com correção de viés (smearing de Duan, ou correção sob heterocedasticidade), em vez de só a inversa e a correção plug-in.
- **Origem**: status, linha "Regressão e Inferência" ("retransformação apenas `inverse_function`"); `crates/aimob-engine/src/linear/retransformation.rs:241` ("smearing e correção heterocedástica não são implementados"); [ADR 0024](../adr/0024-pendencias-do-motor-na-regua-do-laudo.md), que obriga justificativa profissional para retransformação enviesada sob heterocedasticidade.
- **Esforço**: M. A função é local no motor, mas a escolha do estimador vira campo do resultado e do laudo, e o hash da execução passa a depender dela.
- **Toca**: `aimob-engine`, política estatística, `aimob-core` (relatório de inferência), `ASSEMBLY_VERSION` se o laudo transcrever o estimador, `apps/web` (`Retransformation.tsx`).

### P5. Backup local periódico ou lembrete de backup

- **O que muda**: o avaliador não perde o banco local por esquecer de exportar. Hoje o backup só existe quando ele pede.
- **Origem**: status, linha "Backup e Restauração" ("Portabilidade manual via arquivo `.zip`").
- **Esforço**: M. A exportação atômica (`crates/aimob-core/src/backup.rs`, `VACUUM INTO` e manifesto) já existe. Faltam a preferência local (como `update-preferences.json` em `updates.rs`), o disparo ao abrir ou fechar o app, a rotação dos arquivos e o aviso na UI. Sincronização em nuvem fica fora: contraria o [ADR 0042](../adr/0042-arquitetura-offline-tauri-sqlite.md).
- **Toca**: `apps/desktop` (gatilho e preferência), `aimob-core` (rotação), `apps/web`. Sem migração.

### P6. Incidente de integridade por item, em vez de recusar a lista inteira

- **O que muda**: quando o selo de uma avaliação diverge, o avaliador continua vendo as outras e vê aquela marcada como incidente. Hoje a lista inteira some com um erro.
- **Origem**: [ADR 0049](../adr/0049-selo-conferido-no-nucleo-nao-no-adapter.md), Consequências ("Mostrar o item como incidente de integridade, sem derrubar a lista, é decisão de interface para outra issue"); `crates/aimob-core/src/service/appraisals.rs:8` ("A list with one appraisal diverging from its seal is refused whole").
- **Esforço**: M. A forma da resposta muda (lista de itens ou incidentes), e isso atravessa núcleo, fio e UI. A regra de recusa continua no núcleo, como o ADR 0049 manda.
- **Toca**: `aimob-core` (`sealed_read`, serviços de listagem), `apps/desktop`, `protocols/ipc/0.1.0/wire-fixtures.json`, `packages/contracts`, `apps/web` (lista e histórico).

### P7. Menos atrito na confirmação de revisão do rascunho

- **O que muda**: o avaliador gasta menos passos para transformar edição em revisão selada, sem perder a justificativa nem a concorrência otimista.
- **Origem**: status, linha "Casos, Dossiê e Amostra" ("Edições de rascunho exigem salvamento explícito para gerar nova revisão selada"). O rascunho de recuperação e o coordenador de transição (`CONTEXT.md`, "Fluxo guiado e rascunho de recuperação") já evitam a perda, mas não reduzem o atrito.
- **Esforço**: M. O formato da solução está em aberto. **Conflito**: salvar sozinho contraria o `CONTEXT.md`, que define revisão como ato explícito com justificativa. A candidata cabe se ficar na ergonomia (justificativa sugerida, confirmação agrupada), não se virar autosave de revisão.
- **Toca**: `apps/web` (Workbench, `recovery.ts`), talvez `aimob-core` se a justificativa sugerida vier do núcleo.

### P8. Envoltório do suporte multivariado além de 3 dimensões e 150 pontos

- **O que muda**: com mais de três variáveis independentes, ou com amostras grandes em 3D, o avaliador continua recebendo a verificação de extrapolação do suporte.
- **Origem**: [ADR 0043](../adr/0043-suporte-multivariado-do-avaliando.md), Consequências ("O envoltório para em três dimensões e em 150 pontos distintos em 3D [...]; ampliar exige nova versão do contrato").
- **Esforço**: G. O limite existe pelo custo da enumeração, então ampliá-lo pede outro algoritmo (ou aproximação declarada), nova versão do contrato e benchmark ([`docs/benchmarks/`](../benchmarks/)).
- **Toca**: `aimob-engine` (suporte), contrato do bloco `support`, `ASSEMBLY_VERSION` se a memória do suporte mudar, `apps/web` (`SupportPanel`).

### P9. Conclusão profissional na vertical de fatores

- **O que muda**: o avaliador que usa tratamento por fatores consegue adotar valor e emitir laudo. Hoje a memória de fatores sai como rascunho de evidências, com prontidão bloqueada.
- **Origem**: [ADR 0045](../adr/0045-memoria-de-fatores-offline.md), Consequências ("Revisão, submissão e assinatura da memória ficam fora: dependem da conclusão profissional que a família estatística ainda não permite"); `CONTEXT.md`, "Memória de tratamento por fatores" (o domínio de adoção central responde sem valor).
- **Esforço**: G. Primeiro é preciso decidir o domínio: que estimativa a vertical de fatores pode adotar e sob qual grau. Só depois vem o código. Provável ADR novo.
- **Toca**: `aimob-core` (adoção, conclusão, `factor_documents`), `aimob-engine` (fatores), `ASSEMBLY_VERSION`, migração SQLite, `normative/profiles` (a vertical declara a `2011.v4`), `apps/web`, `docs/adr/`.

### P10. Revisão por segunda pessoa no modo offline

- **O que muda**: um segundo profissional pode revisar o laudo, por exemplo recebendo um pacote exportado e devolvendo um parecer selado.
- **Origem**: status, linha "Interface Web / IPC" ("Sem [...] revisão independente por segunda pessoa"); `CONTEXT.md`, "Revisão profissional" e a regra de `completed`, que exige revisão independente.
- **Esforço**: G. **Conflito**: o [ADR 0042](../adr/0042-arquitetura-offline-tauri-sqlite.md) suspende a revisão por segunda pessoa no modo offline, então a candidata pede um ADR que a reabra sem login. O formato de troca seria uma extensão do pacote de backup. Fica perto do limite "fora do escopo" do mapa #4 (volta online).
- **Toca**: `docs/adr/`, `aimob-core` (backup e revisão), migração SQLite, IPC, `apps/web`.

### P11. Laudo em PDF/A-2b validado

- **O que muda**: o laudo sai num formato de arquivamento, com evidência de validação. Hoje o PDF derivado é fiel ao DOCX, mas não é PDF/A.
- **Origem**: status, linha "Enquadramento, Decisão e Laudo"; [ADR 0044](../adr/0044-pdf-do-laudo-por-conversor-local.md), Consequências; `CONTEXT.md`, "Evidência de validação PDF/A".
- **Esforço**: ver ticket de viabilidade (#6).
- **Toca**: `aimob-core` (`report_pdf`), provável migração (evidência de validação), `apps/web`.

### P12. Assinatura digital ICP-Brasil do laudo

- **O que muda**: o avaliador entrega o laudo assinado com certificado ICP-Brasil, sem sair do AIMOB.
- **Origem**: status, linha "Enquadramento, Decisão e Laudo" ("sem assinatura digital ICP-Brasil"); [ADR 0044](../adr/0044-pdf-do-laudo-por-conversor-local.md), Consequências; [ADR 0003](../adr/0003-professional-appraisal-aggregate.md) (a integração de assinatura ainda exige contratos e validação independente).
- **Esforço**: ver ticket de viabilidade (#6).
- **Toca**: `aimob-core`, `apps/desktop` (acesso ao certificado A1 ou ao token A3), migração (evento de assinatura), `apps/web`. Depende de P11, se a assinatura for PAdES.

## Candidatas de engenharia e operação

### E1. Reescrever `docs/IMPLEMENTATION_STATUS.md` a partir do código

- **O que muda**: quem mantém ou tria o backlog lê na coluna "Limite" o que de fato falta. Hoje quatro das oito linhas listam limites já resolvidos (veja o achado transversal acima), e o documento é a fonte declarada do mapa #4.
- **Origem**: comparação do status (data 2026-11-21) com `updates.rs`, `scripts/release/windows.mjs`, `diagnostics.rs:344`, `robust.rs:109` e os painéis de fatores.
- **Esforço**: P. É texto, conferido linha a linha contra o código.
- **Toca**: só `docs/`.

### E2. Marcar como históricos os documentos da arquitetura congelada

- **O que muda**: um agente ou mantenedor não toma por vigente a verificação de uma arquitetura que não está no repositório.
- **Origem**: [`postgres-integration.md`](../verification/postgres-integration.md), [`rust-supabase-rebuild.md`](../verification/rust-supabase-rebuild.md), [`fresh-database-bootstrap.md`](../verification/fresh-database-bootstrap.md), [`dossier-604.md`](../verification/dossier-604.md), [`appraisal-draft-autosave.md`](../verification/appraisal-draft-autosave.md) e [`rust-workspace.md`](../verification/rust-workspace.md) descrevem Docker Compose, PostgreSQL, `apps/api` e `scripts/runtime/dossier-smoke.mjs`, que não existem em `main`. Os ADRs 0026 a 0040 seguem com `Status: Accepted`, embora o ADR 0042 os suspenda.
- **Esforço**: P. Um cabeçalho "histórico, arquitetura suspensa pelo ADR 0042" em cada arquivo e a linha de status dos ADRs. Precisa de critério para não reescrever ADR aceito: só o status muda.
- **Toca**: `docs/verification/`, `docs/adr/`.

### E3. Canal de atualização publicado (auto-updater)

- **O que muda**: o avaliador recebe versões novas sem baixar o instalador à mão.
- **Origem**: status, linha "Fundação Desktop" ("sem auto-updater"). O código existe (`apps/desktop/src-tauri/src/updates.rs`, #745) e o build só o liga com chave e endpoint. Falta o canal: onde hospedar o `latest.json` assinado e como a chave privada é guardada.
- **Esforço**: ver ticket de viabilidade (#6).
- **Toca**: `scripts/release/windows.mjs`, `apps/desktop/src-tauri/tauri.conf.json`, hospedagem externa.

### E4. Instalador assinado

- **O que muda**: o Windows SmartScreen deixa de alertar o avaliador na instalação.
- **Origem**: status, linha "Fundação Desktop" ("sem [...] assinatura digital de instalador"). `scripts/release/windows.mjs` já integra `signtool`; falta o certificado.
- **Esforço**: ver ticket de viabilidade (#6).
- **Toca**: `scripts/release/`, máquina de publicação.

### E5. Teste de contrato do cliente em memória exaustivo

- **O que muda**: um método novo do `AimobClient` sem schema de resposta no teste de contrato passa a reprovar na compilação, em vez de passar em silêncio.
- **Origem**: [ADR 0048](../adr/0048-cliente-em-memoria-como-duble-de-armazenamento.md), Consequências ("O mapa de schemas do teste de contrato é parcial [...]. Torná-lo exaustivo [...] faria o compilador cobrar o item 4"); `apps/web/src/client/memory-client.contract.test.ts:13` (`Partial<Record<keyof AimobClient, …>>`).
- **Esforço**: P. Trocar o tipo por `Record` e listar explicitamente os métodos sem resposta.
- **Toca**: `apps/web/src/client` (só teste).

### E6. Smoke e2e no gate local sem provisionamento manual

- **O que muda**: o teste ponta a ponta do app instalado roda no `pre-push` quando o diff toca `apps/desktop` ou `apps/web`, sem depender de lembrar a flag nem de um `msedgedriver` posto à mão.
- **Origem**: `scripts/agents/verify-local.mjs:20` (o e2e só entra com `--e2e`); a memória do projeto registra que "tauri-driver não iniciou" significa falta do `msedgedriver` fora do PATH (`AIMOB_MSEDGEDRIVER`).
- **Esforço**: M. Baixar ou localizar o driver na versão do WebView2, decidir quando o escopo do diff pede e2e (`gate-scope.mjs`) e manter o tempo do gate aceitável.
- **Toca**: `scripts/agents/`, `scripts/e2e/`.

### E7. Campanha de referência para os diagnósticos ainda não qualificados

- **O que muda**: White, Wald F robusto, normalidade e os demais diagnósticos ganham oráculo independente, como já têm OLS, intervalos e HC0–HC3.
- **Origem**: [`reference-campaign.md`](../verification/reference-campaign.md), seção Limites ("diagnósticos completos [...] continuam não qualificados"); status, linha "Regressão e Inferência" ("não há homologação nem claim normativo").
- **Esforço**: M. O harness (`scripts/runtime/reference-*.mjs`, `test/reference/derive-oracle.py`) existe. Falta derivar os oráculos com fonte primária e fixar seus hashes na política.
- **Toca**: `scripts/runtime/`, `test/reference/`, política estatística. Não muda o motor, a menos que a campanha ache divergência.

### E8. Coleta de temporários abandonados e varredura mais estreita

- **O que muda**: o disco do avaliador não acumula temporários de uma gravação interrompida, e excluir uma avaliação continua rápido com o banco grande.
- **Origem**: [ADR 0046](../adr/0046-remocao-de-arquivos-sem-referencia.md), Consequências ("A varredura lê o banco inteiro a cada exclusão [...]"; "Temporários abandonados por uma queda durante a gravação continuam fora da varredura").
- **Esforço**: P. Uma limpeza de temporários antigos na abertura e, se medir lento, consulta só das colunas de artefato.
- **Toca**: `aimob-core` (`blob_sweep.rs`, `blobs.rs`). Sem migração.

### E9. Sair do Bun canary para a 1.5 estável

- **O que muda**: o toolchain deixa de depender de um canary (`bun@1.5.0-canary.1` em `package.json`), que pode trazer regressão.
- **Origem**: [ADR 0047](../adr/0047-bun-lint-e-typescript-7.md), Consequências ("Quando o Bun 1.5 sair estável, troque o pin para ele").
- **Esforço**: P, mas só quando a 1.5 estável existir. Até lá, a candidata está bloqueada por fator externo.
- **Toca**: `package.json`, `bun.lock`.

### E10. Modelos de issue e de PR

- **O que muda**: quem abre issue ou PR pelo site recebe formulário em português, com aviso de dados sensíveis e o checklist do gate local.
- **Origem**: PR aberto [#3](https://github.com/ale-arc/AIMOB/pull/3) (`chore(github): modelos de issue e de PR`). O próprio PR diz que espera o #2 (CI), que está fora do escopo.
- **Esforço**: P. O trabalho está pronto. Falta desacoplá-lo do #2 e decidir o merge.
- **Toca**: `.github/`.

## Fora do inventário

- **Volta online, multi-empresa, sincronização e login** (status, linhas "Persistência e Arquivos", "Interface Web / IPC" e "Backup e Restauração"): o mapa #4 os põe fora do escopo, e o ADR 0042 fixa o destino offline.
- **CI do GitHub Actions** (PR #2): fora do escopo por regra do `AGENTS.md`.
- **TODO/FIXME**: a busca por `TODO|FIXME|XXX|HACK|todo!|unimplemented!` em `apps/` e `crates/` (arquivos `.rs`, `.ts` e `.tsx`) não achou nenhuma pendência. O único acerto é o texto "DADOS · MÉTODO · DECISÃO · LAUDO" em `RuntimeApp.tsx:547`. As pendências do código estão declaradas em comentário de domínio e em campos `unavailable_reason`, que entraram acima pelas candidatas P3, P4 e P6.
