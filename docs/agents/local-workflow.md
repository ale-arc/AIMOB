# Rotina local do agente

Decisões definidas na discussão de [Padronizar recuperação de ferramentas, gates locais e integridade das skills](https://github.com/ale-arc/aimob-privado/issues/652).

Os controles são executados pelos comandos abaixo. Os comandos individuais continuam disponíveis conforme a [validação local do README](../../README.md#validação-local); suas implementações vivem em [package.json](../../package.json).


```sh
bun run verify:local
bun run hooks:install
bun run hooks:remove
bun run skills:check
```
## Gate de código

Antes da publicação de uma mudança de código, executar o gate local completo. O agregador cobre os quatro scripts exigidos por [AGENTS.md](../../AGENTS.md) pelos scripts por linguagem que os compõem: roda o `version:check` e o `numbering:check` (número de ADR ou de perfil normativo repetido) e então a trilha JS e a trilha Rust em paralelo, como descreve a [validação local do README](../../README.md#validação-local). Cada trilha só roda se o diff contra `origin/main` tocar algo que ela verifica; `--full` roda as duas de qualquer forma.

Depois das trilhas vem o smoke e2e, se o diff tocar `apps/desktop` ou `apps/web` (Markdown não conta). `--e2e` força o roteiro completo no lugar dele, e `--no-e2e` pula os dois; a linha `E2E:` da saída diz o que foi decidido. Um gate aprovado com `--no-e2e` não aprova o smoke: o `pre-push` ainda o roda, e só `git push --no-verify` o dispensa ali. Sem diff para ler, ou com `--full`, o gate é completo e inclui o smoke. Veja [Teste de fumaça](#teste-de-fumaça-do-aplicativo-empacotado).

As regras de escopo ficam em [`gate-scope.mjs`](../../scripts/agents/gate-scope.mjs), e a primeira que casa decide. Um caminho sem regra roda as duas trilhas. Antes de acrescentar uma pasta à lista que não roda trilha, confira se algum teste a lê. Uma pasta nova lida por testes de uma linguagem só vai para a regra dessa trilha, com um caso em `gate-scope.test.mjs`. Cada trilha para no primeiro passo que falha e mostra só a saída dele; o gate propaga o código de saída da primeira trilha que falhou. Os comandos individuais permanecem disponíveis para diagnóstico.

O gate padrão não roda o `rust:check`, que o `rust:clippy --all-targets` já cobre, nem o build de release (`rust:build`), que só pega erros do próprio perfil e custa mais de um minuto mesmo incremental. Use `bun run verify:local --release` antes de gerar uma versão ou quando a mudança mexer em perfil, `cfg` ou configuração de build. O e2e compila o app de release, mas com a feature `e2e`.

Um gate aprovado registra a árvore que verificou e os passos que passaram ([`gate-stamp.mjs`](../../scripts/agents/gate-stamp.mjs)). A árvore é a da pasta de trabalho, com as mudanças não commitadas e os arquivos novos fora do `.gitignore`. Se a próxima chamada encontra a mesma árvore e só pede passos já aprovados, termina em menos de um segundo, sem rodar nada. É o caso do `pre-push` logo depois de um `verify:local` manual, que antes repetia o gate inteiro (47s numa medição). Qualquer arquivo mudado, um passo ainda não aprovado (`--release`, `--e2e`, ou o smoke pulado antes com `--no-e2e`) ou `--fresh` roda o gate de novo. O registro mora no diretório Git da worktree, fora do repositório. Ele não vê o que fica fora da árvore, como `node_modules` e o toolchain instalado: depois de um `bun install` ou de trocar o toolchain sem mudar arquivo versionado, use `--fresh`.

O comando é obrigatório no fluxo de publicação, e o hook `pre-push` que o executa é padrão. O hook barra o push; a CI do GitHub Actions repete as trilhas JS e Rust depois, em cada PR e na `main`.

- O `postinstall` da raiz roda `hooks.mjs install --soft` a cada `bun install`. A instalação usa o diretório de hooks indicado pelo Git, sem modificar `core.hooksPath`, e por isso vale para a checkout principal e para todas as worktrees.
- Um `pre-push` existente de outra origem é preservado. A instalação branda só avisa e não reprova o `bun install`; `bun run hooks:install` continua falhando nesse caso, com orientação de integração manual.
- A remoção (`bun run hooks:remove`) só apaga o arquivo que coincide com o hook AIMOB; personalizações posteriores são preservadas e causam recusa de remoção. Um `bun install` seguinte reinstala o hook.
- `git push --no-verify` pula o hook uma vez. Isso não dispensa a validação: rode `bun run verify:local` antes de publicar.

Registrar comando, versões das ferramentas, duração e resultado; não declarar aprovação sem executar as verificações. Alterações posteriores no escopo validado exigem validação correspondente antes da publicação.

A implementação é um agregador simples dos comandos atuais. A [ADR 0040](../adr/0040-reconstrucao-rust-supabase.md) substituiu a estratégia anterior de migração; o runner descrito na ADR 0037 não é a base desta melhoria.

### Testes Rust com nextest

O `rust:test` roda `cargo nextest run`, que executa os binários de teste em paralelo e cada teste num processo próprio, e depois `cargo test --doc`, porque o nextest não roda doctests. Instale com `cargo install --locked cargo-nextest`. Para um crate ou um teste só, `cargo nextest run -p aimob-engine <filtro>`; o `cargo test` continua funcionando para diagnóstico.

Os testes de integração de cada crate formam um binário só, `tests/integration.rs`, que declara cada arquivo de `tests/` como `mod` (`autotests = false` no `Cargo.toml`). Com um binário por arquivo, eram cerca de 70 binários, e cada um ligava o crate e todas as dependências de novo. Depois de uma mudança no `aimob-core`, o build dos testes gastava 772s de CPU (58s de relógio numa máquina de 20 núcleos); com um binário por crate, gasta 66s (24s). Um arquivo novo em `tests/` entra como `mod` em `tests/integration.rs`, e o teste `every_test_file_is_a_module_of_this_binary` reprova se faltar. Para rodar um arquivo só, filtre pelo nome do módulo: `cargo nextest run -p aimob-core backup_integration`, ou `cargo test -p aimob-core --test integration backup_integration`.

O `rust:reference` compila o exemplo `reference-command` com `--workspace`, e a campanha o executa sem `-p`. Assim as features das dependências são as mesmas do build dos testes, que já compila o exemplo. Com `-p aimob-core`, as dependências compartilhadas com o desktop mudavam de features e recompilavam: de 46s a 85s por execução na CI. Os testes da campanha rodam ao mesmo tempo (`test.concurrent`), cada um na sua pasta temporária, porque passam quase todo o tempo esperando o executor: 9,4s em série, 5,4s simultâneos.

Um linker mais rápido (`-Clinker=rust-lld`) foi medido e descartado: no build incremental dos testes, a mediana ficou em 19,4s, contra 14,5s com o linker padrão do MSVC.

### Prioridade de CPU

O `verify:local` baixa a própria prioridade para abaixo do normal, e todo processo que ele abre herda a prioridade baixa: cargo, nextest, bun, tsc. A máquina continua respondendo durante o gate, que só perde CPU quando outro programa a pede. `AIMOB_GATE_PRIORITY=normal` desliga isso. Com `sccache`, quem roda o `rustc` é o servidor do cache, que fica com a prioridade de quem o iniciou. Se ele já estava rodando, a compilação segue na prioridade normal.

O perfil dev compila as dependências com `opt-level = 2` e o `aimob-engine` com `opt-level = 1` ([Cargo.toml](../../Cargo.toml)). Os testes de fatores são cálculo puro e ficavam metade do tempo da suíte sem otimização. A troca de perfil recompila as dependências uma vez.

### Limite de gates simultâneos

No máximo dois gates rodam ao mesmo tempo na máquina, somando todas as worktrees e checkouts ([`gate-slot.mjs`](../../scripts/agents/gate-slot.mjs)). O terceiro espera e diz por quem espera e desde quando, e repete a linha a cada minuto. Depois da espera, refaz o escopo e as conferências rápidas, porque a árvore pode ter mudado. A espera conta no tempo do `git push`, por causa do `pre-push`: dê folga ao limite de tempo da chamada, ou rode o `verify:local` em segundo plano antes.

- `AIMOB_GATE_LIMIT` muda o limite. Só vale inteiro a partir de 1; outro valor fica no padrão, com aviso. Um número alto, como 99, na prática tira o limite. O valor é de cada gate: um com limite 1 só disputa a primeira vaga e pode rodar ao lado de outro, com limite 2, que está na segunda.
- Não ocupam vaga o gate cuja árvore já está aprovada, o que reprova no `version:check` ou no `numbering:check` e o que não tem trilha, build de release nem e2e a rodar.
- Cada vaga é uma trava do sistema operacional num arquivo de `~/.aimob-gate`, e ela some com o processo do gate. Não há vaga presa a limpar à mão. Se um gate é morto à força, os passos que ele abriu podem continuar rodando por um tempo com a vaga já livre.
- Só entra na conta o gate de um checkout que já tem este módulo. Não há fila: a vaga liberada fica com quem tentar primeiro.

O padrão saiu de uma rodada de medição em 12/12/2026, com 20 núcleos, 32 GB e outras sessões abertas. Cada gate rodou `--full --no-e2e --fresh` numa worktree própria, já compilada, depois de tocar o `aimob-engine`. O e2e ficou de fora porque quatro builds de release simultâneos não cabem nessa memória.

| Gates | Limite | Todos prontos | Média por gate, com a espera | `js:test` mais lento | Menor memória livre | Falhas |
| ----- | ------ | ------------- | ---------------------------- | --------------------- | ------------------- | ------ |
| 1     | sem    | 170s          | 170s                         | 86s                   | 5,9 GB              | 0      |
| 2     | sem    | 302s          | 302s                         | 109s                  | 3,4 GB              | 0      |
| 2     | 1      | 428s          | 364s                         | 198s                  | 4,8 GB              | 0      |
| 4     | sem    | 371s          | 354s                         | 238s                  | 0,0 GB              | 0      |
| 4     | 2      | 516s          | 385s                         | 131s                  | 2,8 GB              | 0      |
| 4     | 1      | 709s          | 465s                         | 115s                  | 4,3 GB              | 0      |

O limite não acelera o conjunto: sem ele, quatro gates terminam antes. O que ele protege é a memória, que quatro gates esgotaram, e a folga dos testes: o `js:test`, onde ficam os de tela, levou quase o dobro sem limite (com dois gates, a tabela mostra o contrário, por ruído). Nenhum teste estourou o tempo nesta rodada, então ela não reproduziu as falhas que a #141 relata. Com limite 2, a média por gate subiu 9% e sobraram 2,8 GB; com limite 1, subiu 31%. Por isso o padrão é 2. Foi uma rodada só, com ruído: nas duas linhas de limite 1, gates que rodaram sozinhos levaram de 134s a 300s.

### Testes JS em paralelo

A suíte do `apps/web` roda com `bun test --parallel=4`: quatro processos, cada arquivo num ambiente global novo, de modo que o estado do Happy DOM de um arquivo não chega a outro. Antes era `--parallel=1`, com o mesmo isolamento em um processo só. Com quatro, a suíte cai de 9–11s para 4–5s; oito não acrescenta nada, e no gate a trilha Rust disputa a CPU ao mesmo tempo. A troca foi conferida em cinco rodadas seguidas e três em ordem aleatória (`--randomize`), sem falha.

O `--timeout 30000` dessa suíte existe pela disputa de CPU com a trilha Rust e com gates de outras worktrees. Uma tela leva décimos de segundo com a máquina livre; com a CPU saturada, 34 testes de 17 arquivos passaram dos 5 s padrão do Bun e o mais lento levou 20 s. O limite fica na linha de comando porque um `setDefaultTimeout` no preload, sem `--parallel`, só vale para o primeiro arquivo. Para rodar várias telas à mão numa máquina ocupada, repita a opção. Nos demais pacotes e em `scripts/`, vale o padrão de 5 s, e um teste que sobe subprocesso declara o próprio limite com `subprocessTest`.

Em `scripts/agents/controls.test.mjs`, os testes do gate rodam com `test.concurrent`: cada um sobe uma dezena de processos `bun` numa pasta temporária própria e passa quase todo o tempo esperando por eles. As pastas são apagadas no `afterAll`, porque um `afterEach` apagaria as de testes que ainda estão rodando. Um teste novo do gate usa `runGate`, que é assíncrono; o `spawnSync` bloquearia os testes simultâneos.

### Cache de compilação Rust

Cada checkout e cada worktree tem a sua `target`, e sem cache a primeira verificação numa worktree nova recompila Tauri e todas as dependências. O `sccache` guarda as compilações das dependências num diretório só da máquina, e as worktrees seguintes reaproveitam o que outra já compilou. Fica na configuração do Cargo do usuário, não no repositório, para um ambiente sem `sccache` continuar compilando:

```toml
# ~/.cargo/config.toml
[build]
rustc-wrapper = "sccache"

[env]
SCCACHE_DIR = "C:/Users/<usuário>/.cache/sccache"
SCCACHE_CACHE_SIZE = "30G"
```

Grave as mesmas duas variáveis também no ambiente do usuário (`setx SCCACHE_DIR …`, `setx SCCACHE_CACHE_SIZE 30G`). Um `sccache --show-stats` chamado direto do shell inicia o servidor sem passar pelo `[env]` do Cargo, e o servidor fica com o diretório padrão até ser parado. O `SCCACHE_DIR` fica fora do `%LOCALAPPDATA%`, onde o app do Claude enxerga uma cópia própria, para o cache ser um só dentro e fora dele.

O ganho medido é de cerca de 25% num build frio. Clippy mais compilação dos testes, numa `target` vazia, levaram 359s sem cache e 265s com o cache cheio. O que fica de fora: os crates do workspace (incrementais, que o `sccache` não guarda), os crates com build script (o `OUT_DIR` muda com a `target`) e a ligação dos binários. `sccache --show-stats` mostra acertos e falhas. Um compartilhamento da `target` inteira (`CARGO_TARGET_DIR`) foi descartado: o lock da `target` faria cada sessão esperar a outra.

## Revisão antes do PR

A revisão roda em subagentes, com o contexto limpo. Com a mudança commitada e antes de abrir o PR, rode a skill `code-review` contra `origin/main`: ela dispara um subagente para os padrões ([CODING_STANDARDS.md](../../CODING_STANDARDS.md)) e outro para a issue. A revisão termina quando cada achado dos dois eixos foi corrigido ou tem uma resposta escrita. Registre na seção "Revisão" do PR quantos achados houve por eixo e o destino de cada um; "nenhum achado" também se registra. Depois de corrigir, rode o gate de novo.

Na `main`, o GitHub só aceita merge de branch atualizada. Se outro PR entrou antes, traga a `origin/main` por merge e espere a CI; repita a revisão só se o merge pediu resolução de conflito em código.

## Contrato de fio do IPC

`protocols/ipc/0.1.0/wire-fixtures.json` guarda argumentos e respostas de cada comando Tauri, e `bun run test` reprova quando o Rust e `@aimob/contracts` divergem. Regenere o arquivo ao mudar um DTO serializado, um comando, seus parâmetros ou algo que altere o conteúdo calculado (como `ASSEMBLY_VERSION`), e de novo depois de atualizar a branch com `origin/main`, antes de abrir o PR. O comando, o que cada teste cobre e como registrar um comando novo estão no [README do protocolo](../../protocols/ipc/0.1.0/README.md#regenerar).

## Teste de fumaça do aplicativo empacotado

`bun run test:e2e` exercita o que as outras camadas não alcançam: o executável real, a WebView2, o bundle de `vite build`, a CSP de `tauri.conf.json` e o diretório de dados. O pré-requisito é o `tauri-driver`, descrito no [README](../../README.md#teste-de-fumaça-do-aplicativo-empacotado).

```sh
bun run test:e2e              # compila e roda
bun run test:e2e --no-build   # reaproveita o executável já compilado
bun run test:e2e:smoke        # compila e roda só o começo do roteiro
bun run verify:local --e2e    # gate do diff seguido do roteiro completo
bun run verify:local --no-e2e # gate sem o smoke que o diff pediria
```

O `verify:local`, e com ele o `pre-push`, roda só o smoke, e só quando o diff toca `apps/desktop` ou `apps/web`: abre o aplicativo vazio, grava o perfil, confere o backup periódico da abertura, cria uma avaliação, recarrega a interface, abre a avaliação e confere que a WebView não registrou erro. A CI não roda e2e. Quase todo o tempo é do build de release em `target/e2e`; o smoke em si leva 3s. Medido numa máquina de 20 núcleos, o acréscimo ao gate foi de 12s sem nada a recompilar, 31s recompilando só o crate do aplicativo e 133s recompilando também o núcleo. Na primeira vez numa worktree, o build levou 200s.

### Obtenção do `msedgedriver`

A versão do `msedgedriver` tem de ser a da WebView2 instalada. O script ([`edge-driver.mjs`](../../scripts/e2e/edge-driver.mjs)) lê essa versão no registro do Windows e usa, nesta ordem:

1. o executável indicado em `AIMOB_MSEDGEDRIVER`, sem conferir a versão;
2. `~/.aimob-e2e/<versão>/msedgedriver.exe`, se já existir;
3. o pacote dessa versão baixado de `msedgedriver.microsoft.com`, que passa a ocupar o caminho acima.

O pacote só entra no cache depois de duas conferências. O MD5 tem de ser o que a Microsoft publica nos cabeçalhos do download, o que acusa transferência corrompida. O executável tem de ter assinatura Authenticode válida da Microsoft, o que prova a origem; não há SHA-256 publicado. Se a rede, o hash ou a assinatura falhar, o script diz qual foi e não deixa nada no cache. Quando a WebView2 se atualiza, o gate seguinte baixa a versão nova ao lado da antiga, que pode ser apagada à mão.

Variáveis opcionais do teste de fumaça: `AIMOB_MSEDGEDRIVER` (caminho de um `msedgedriver.exe` a usar no lugar do cache) e `AIMOB_TAURI_DRIVER` (caminho do `tauri-driver`, padrão `~/.cargo/bin`).

### Como funciona

- O build usa a feature Cargo `e2e` e o diretório de destino `target/e2e`, separado do build distribuível. Sem a feature, os ganchos de `apps/desktop/src-tauri/src/e2e.rs` não entram no executável.
- No build `e2e`, o aplicativo exige `AIMOB_E2E_DATA_DIR` (diretório de dados) e `AIMOB_E2E_DIALOG_DIR` (resposta dos diálogos nativos de salvar e abrir, que o WebDriver não alcança). O script cria ambos num diretório temporário, mais o perfil da WebView2 (`WEBVIEW2_USER_DATA_FOLDER`), e apaga tudo na aprovação. Na reprovação, mantém e informa o caminho.
- Um script de inicialização do build `e2e` registra erros de console, exceções, rejeições e violações de CSP; o roteiro reprova se houver algum.
- O roteiro (`scripts/e2e/journey.mjs`) dirige pela interface o perfil, a lista, a exclusão, o backup e a restauração. As etapas técnicas do caso (importação da amostra de `scripts/e2e/fixtures`, regressão, enquadramento, decisão e laudo) passam pela ponte IPC da própria WebView, com os argumentos que a interface usa.
- Depois da restauração, o roteiro roda o contrato de comportamento do `AimobClient` (`apps/web/src/client/contract/cases.ts`) contra o `TauriClient` real, com um invocador que passa pela ponte IPC (`scripts/e2e/client-contract.mjs`). São os mesmos casos que `bun run test` roda contra o `MemoryAimobClient`. Um caso que reprova só aqui indica que o fake diverge do núcleo: corrija o fake, não o caso.
- No fim, o script fecha o aplicativo, grava um arquivo órfão em `data/blobs/sha256/` e reabre (`scripts/e2e/opening-sweep.mjs`). A varredura pedida pelo `on_page_load` precisa remover o órfão e manter a fotografia e o laudo, que o banco cita. O smoke confere o backup periódico que o mesmo evento pede, e a reabertura confere que ele não se repete dentro do intervalo. São os únicos testes dessa ligação: o runtime simulado do Tauri não emite o evento.

## Suítes de conformidade das portas

Um adaptador novo de `AppraisalStore`, `BlobStore` ou `AimobClient` só entra se passar a suíte da sua porta (#809). Onde mora cada uma e como invocá-la está no [README](../../README.md#costuras-explícitas-para-retorno-online--multi-empresa). Uma garantia nova da porta vai para a suíte, não para um teste do adaptador. O teste do adaptador fica com o que só ele tem, como os triggers do SQLite ou os temporários do disco local.

## Integridade das skills

O verificador de skills é estrito e separado do gate de código. Sua entrada é `skills-lock.json`, o registro único das skills do projeto. Para cada registro, ele verifica a presença de `.agents/skills/<nome>/SKILL.md` e informa precisamente quais entradas estão ausentes.

As skills vivem em dois lugares, um por agente, ambos derivados do registro:

- `.agents/skills/`, ignorado pelo Git e instalado a partir do registro. É a pasta que o Codex lê.
- `.claude/skills/`, versionado. É a pasta que o Claude Code lê. Toda skill dela precisa ter registro; uma skill avulsa reprova a verificação.

A skill `decidir` é própria do AIMOB: a fonte é `.claude/skills/decidir/`, e o registro aponta para este repositório. Quem a mudar copia a pasta para `.agents/skills/decidir/` e atualiza o `computedHash`: o SHA-256 do caminho relativo (com `/`) seguido do conteúdo de cada arquivo da pasta, em ordem de caminho. O verificador confere só o formato desse valor, não se ele está em dia.

Não existe uma terceira cópia: a antiga `agent/skills/` não era lida por nenhum agente e foi removida.

- Registro sem arquivo, registro inválido ou arquivo de registro ilegível resulta em saída não zero.
- Um checkout sem skills instaladas recebe um erro de instalação ausente com orientação de preparação. Esse resultado não bloqueia o gate de código.
- Uma skill local sem registro não é removida nem incorporada automaticamente ao registro.
- A verificação não instala, atualiza, apaga arquivos nem corrige o registro. Uma reconciliação é uma ação explícita.

Essa separação conserva a distinção entre qualidade do código versionado e preparação local do agente: `.agents/` é ignorado pelo Git e não existe necessariamente em um checkout novo.

### Reconciliação identificada

`writing-great-skills` foi renomeada para `writing-for-agents`, sem alias, no [commit de origem 1fc6573](https://github.com/mattpocock/skills/commit/1fc6573e0e300118ce342fb9365521c9c34eefd4). A sucessora já está registrada e instalada neste ambiente.

O registro obsoleto de `writing-great-skills` foi removido. A sucessora e as demais alterações locais foram preservadas; a versão antiga não foi restaurada.

## Recuperação de ferramentas

Usar este procedimento quando uma chamada não retornar ou ficar sem progresso observável. Uma chamada demorada com progresso ou duração esperada conhecida continua sendo acompanhada pelo mecanismo próprio da ferramenta.

1. Identificar o comando, se ele apenas lê ou modifica estado, e qual chamada ou processo ainda pode estar ativo.
2. Consultar o status disponível com espera progressiva, evitando consultas repetidas a cada segundo. Para uma leitura local curta, aguardar 30 segundos sem resposta e realizar uma última consulta com espera de até 30 segundos antes de tentar a alternativa. Esse orçamento não é um timeout global para comandos demorados.
3. Encerrar a chamada pendente quando houver mecanismo para isso e registrar o resultado. Encerrar a espera ou a célula de orquestração não prova, sozinho, que um processo filho terminou.
4. Para uma leitura, tentar uma única alternativa quando ela for permitida e adequada ao erro observado. Um timeout não concede permissões adicionais; seguir o mecanismo de autorização vigente.
5. Para uma operação que modifica estado, verificar o resultado no destino e o estado da operação anterior antes de repetir. Resultado desconhecido pede reconciliação, não repetição automática.
6. Registrar a evidência observada e a causa comprovada, se houver. Uma alternativa que funciona demonstra recuperação; não determina por si só a causa da falha original.

Após a alternativa falhar ou uma recuperação permanecer insegura por estado desconhecido, explicar o bloqueio e o que falta para resolvê-lo, sem continuar tentativas equivalentes.

## Verificação da implementação

Os testes de comportamento ficam em `scripts/agents/controls.test.mjs`, usando projetos e repositórios Git temporários para comprovar sucesso, falha e preservação dos arquivos. Execute-os com `bun test scripts/agents/controls.test.mjs`; eles também integram `bun run test`. Executar os gates locais aplicáveis e registrar a evidência antes de concluir a issue.
