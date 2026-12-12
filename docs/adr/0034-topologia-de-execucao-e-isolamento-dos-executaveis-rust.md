# ADR 0034: topologia de execução e isolamento dos executáveis Rust

- Status: Accepted; topologia de executáveis substituída pela [ADR 0040](0040-reconstrucao-rust-supabase.md); API, worker e PostgreSQL suspensos pela [ADR 0042](0042-arquitetura-offline-tauri-sqlite.md)
- Data: 2026-08-30
- Escopo: composição do servidor Rust, API, worker, migrações, PostgreSQL, concorrência, observabilidade, encerramento e recuperação

## Contexto

A [ADR 0032](0032-rust-como-runtime-alvo-do-backend-e-do-motor.md) tornou Rust o runtime-alvo de toda implementação server-side do AIMOB, preservando React/TypeScript no frontend e PostgreSQL/PostGIS como sistema de registro. A pesquisa de fundação escolheu Tokio, Axum e SQLx e recomendou uma workspace pequena com executáveis separados para API, worker e migrações. Faltava transformar essa fundação em uma topologia operacional inequívoca: quais processos compartilham código sem compartilhar autoridade, como escalam, com quais credenciais e pools, como trabalhos CPU-bound e documentais convivem, o que readiness significa e como um encerramento ou crash preserva a fila e os artefatos.

O servidor atual já possui garantias que não podem desaparecer na troca de runtime: `aimob_api` e `aimob_worker` operam sem superuser ou `BYPASSRLS`; o tenant da API é contexto local da transação; `background_jobs` conserva claim, lease, heartbeat, cancelamento e tentativas; `LISTEN/NOTIFY` é apenas um acelerador sobre polling; e o runner de migrações mantém manifesto, checksums, baselines, lacuna reservada e ledger próprios. A [ADR 0033](0033-protocolo-de-equivalencia-e-promocao-do-motor-rust.md) acrescenta que o modo de paralelismo integra o escopo qualificado do motor.

A decisão foi confirmada em sessão HITL de wayfinding em [Definir a topologia de execução e o isolamento dos executáveis Rust](https://github.com/ale-arc/aimob-privado/issues/428). Ela define a forma operacional a implementar; não cria runtime produtivo nem promove qualquer componente Rust.

## Decisão

### 1. Uma workspace e três limites de processo

O monólito modular Rust produz três executáveis e imagens independentes a partir do mesmo commit e manifesto de release:

```text
aimob-api       processo HTTP e de aplicação
aimob-worker    processo assíncrono de trabalhos duráveis
aimob-migrate   processo administrativo one-shot
```

Compartilhar workspace, `Cargo.lock`, módulos profundos e adapters não funde seus ciclos de vida. API e worker podem ser replicados independentemente e não conservam estado durável local. O primeiro deploy pode executar uma instância de cada sem introduzir pressuposto de singleton no domínio. O migrador é singleton por execução e nunca fica residente.

O worker é um único produto e um único binário, não um serviço por método. Perfis operacionais podem restringir quais classes de recurso uma instância reivindica; essa especialização não cria outro módulo, protocolo, banco ou autoridade de negócio.

### 2. Credenciais, pools e transações permanecem separados

Cada limite de processo recebe somente sua credencial:

- a API conecta como `aimob_api`;
- o worker conecta como `aimob_worker`;
- somente o migrador recebe uma credencial administrativa dedicada e temporária, capaz de aplicar o protocolo de migrações.

Credenciais não são compartilhadas, embutidas em imagem nem repassadas entre processos. API e worker continuam `NOSUPERUSER` e `NOBYPASSRLS`; o migrador não serve tráfego nem executa jobs.

Cada instância mantém um pool PostgreSQL com orçamento e timeout de aquisição explícitos no perfil de release. Módulos não recebem o pool cru: adapters publicados recebem a capacidade estreita de que precisam. Na API, toda operação tenant-scoped começa uma transação, fixa `app.current_organization_id` localmente como primeira instrução e entrega somente a transação contextualizada aos repositórios. Nenhuma conexão volta ao pool com contexto reutilizável. O worker não inventa contexto tenant para seus caminhos globais; usa as policies e funções próprias do papel da fila.

Cada worker reserva uma conexão dedicada a `LISTEN` fora do pool de claim, heartbeat e transições. Perder essa conexão gera alerta e reconexão, mas não interrompe a correção: varredura inicial e polling permanente continuam obrigatórios.

### 3. A fila é única e os perfis isolam recursos

Um registro versionado associa cada `job_type` conhecido a uma **classe de recurso**. O primeiro escopo possui:

- `numeric`, para kernels matemáticos e estatísticos CPU-bound;
- `documents`, para montagem, conversão, validação e armazenamento documental.

O perfil de uma instância declara uma allowlist de classes. O claim filtra atomicamente somente tipos elegíveis; um worker não reivindica para depois devolver um job incompatível. Tipo desconhecido é recusado explicitamente pelo protocolo de enqueue ou, se já persistido, termina com falha tipada de tipo não suportado. Nunca é ignorado.

Todos os trabalhos permanecem em `background_jobs`. A ordenação é FIFO por conjunto elegível, usando `created_at, id`, inicialmente sem prioridade. Separar classes significa que não há FIFO global entre recursos incapazes de se bloquear mutuamente. Idade da fila, espera e starvation são observados por classe.

### 4. Concorrência é explícita e qualificável

O ponto inicial é deliberadamente conservador:

- uma instância `numeric` executa um job numérico ativo por vez, sobre executor CPU limitado e separado do runtime assíncrono;
- uma instância `documents` executa um job documental ativo por vez, com limites adicionais por adapter ou subprocesso;
- capacidade adicional vem de réplicas independentes, sempre sob os mesmos contratos de claim e idempotência.

Número de jobs, threads de cálculo, subprocessos, conexões e réplicas são configuração explícita do release. Não há ajuste adaptativo invisível durante uma execução. Mudança de paralelismo capaz de afetar resultado, repetibilidade, consumo ou evidência cria o escopo de qualificação correspondente conforme a ADR 0033. Aumentar concorrência exige medição e gates; não exige criar outro serviço de domínio.

### 5. Configuração, saúde e observabilidade são por perfil

A configuração efetiva é tipada e validada antes da readiness. Falta, contradição ou valor inválido em requisito obrigatório impede a instância de aceitar trabalho. A inicialização emite versão e hash sanitizado da configuração efetiva, nunca seus segredos.

Liveness responde somente se o processo e seu loop vital estão funcionais. Readiness responde se a instância pode cumprir o perfil que declarou:

| Processo ou perfil | Dependências obrigatórias para readiness |
| --- | --- |
| API | PostgreSQL sob o papel correto e verifier OIDC inicializado com configuração válida |
| Worker `numeric` | PostgreSQL/fila, executor numérico e contratos exigidos pelo perfil |
| Worker `documents` | PostgreSQL/fila, armazenamento e adapters documentais obrigatórios do perfil |
| Migrador | não expõe readiness persistente; sucesso é o exit code e a verificação do ledger |

OpenTelemetry/OTLP não bloqueia readiness: `tracing` JSON em stdout/stderr é o registro operacional mínimo. `LISTEN/NOTIFY` também não bloqueia porque polling é o caminho corretivo. Um adapter documental obrigatório, ao contrário, não pode faltar em um worker que se declara apto a documentos.

Cada entrada HTTP recebe `requestId`. O contexto operacional persistido do trabalho conserva `correlationId` e `causationId` para relacionar requisição, comando, job e efeitos. Esses identificadores ficam fora do payload do método, do `inputHash` e da decisão de autorização.

Logs e traces usam allowlist de campos e não carregam token, payload completo, segredo ou PII. Métricas aceitam apenas dimensões de cardinalidade limitada, como serviço, operação, `job_type`, classe de recurso, estado e classe de erro; identificadores individuais pertencem a logs/traces. Telemetria é diagnóstico operacional, nunca substituto para auditoria, transição persistida, manifesto ou bundle de evidências.

### 6. Encerramento e cancelamento não fabricam estado

Ao encerrar, a API deixa de aceitar novas conexões, drena requisições dentro do orçamento e então fecha os pools. O worker:

1. interrompe novos claims;
2. mantém heartbeat dos jobs ativos durante a janela declarada;
3. propaga cancelamento cooperativo aos kernels e adapters;
4. aguarda subprocessos dentro de seus limites e, esgotado o orçamento, encerra sua árvore de processos;
5. grava estado terminal somente quando a transição correspondente foi realmente concluída.

Um pedido de cancelamento persiste `cancellation_requested`. Somente o reconhecimento do worker em ponto cooperativo permite gravar `cancelled` atomicamente. Se a instância morrer antes disso, o job continua não terminal e o lease PostgreSQL permite recuperação; a API jamais antecipa `cancelled` por ter recebido o pedido.

Os orçamentos de drenagem são obrigatórios e específicos por processo/perfil no release. Seus valores derivam de medições representativas e entram na evidência operacional. Produção não usa espera infinita nem default implícito otimista.

### 7. Efeitos externos são publicados de forma idempotente

Cada tentativa documental usa workspace temporário próprio. Bytes passam por geração, validação obrigatória e cálculo de hash antes da publicação endereçada por conteúdo. Armazenar bytes não os torna autoritativos: somente a transição PostgreSQL terminal que vincula os hashes exatos publica o artefato para o domínio.

Se o processo cair depois do armazenamento e antes do commit, a repetição pode reutilizar o mesmo conteúdo verificado. Sobras sem referência durável permanecem órfãs e podem ser coletadas por política posterior; nunca aparecem como laudo, resultado ou evidência publicada. Conclusão, falha e cancelamento conservam a atomicidade das tabelas da fila e dos registros que elas governam.

### 8. Migrações são uma fase administrativa exclusiva

`aimob-migrate` roda antes dos novos processos de aplicação, como etapa one-shot da implantação. Além da exclusão da orquestração, adquire advisory lock PostgreSQL e falha fechado se outra migração estiver ativa. API e worker nunca executam migrações implicitamente no startup nem recebem a credencial administrativa.

O executável porta o protocolo AIMOB existente: manifesto, ordem, lacunas reservadas, checksums, compatibilidade de baselines, ledger, atomicidade e verificações posteriores. Não substitui essa autoridade por `sqlx::migrate!` sem equivalência comprovada.

Cada migração e sua entrada de ledger são atômicas. Falha ou interrupção reverte a transação aplicável, não avança parcialmente o ledger e impede que os novos processos recebam tráfego ou trabalho. O runtime anterior permanece disponível conforme o plano de implantação; compatibilidade de schema, dados históricos, shadow e retirada são decididas em tickets próprios do mapa.

## Alternativas consideradas e recusadas

- **API, worker e migrações no mesmo processo:** mistura ciclos de vida, credenciais e falhas, além de expor privilégio administrativo ao tráfego.
- **Microserviço ou fila por método:** multiplica operação e consistência distribuída sem criar novo boundary de domínio.
- **Worker geral com concorrência irrestrita:** permite que CPU, memória ou subprocessos documentais esgotem o runtime e façam heartbeats vencer.
- **Claim seguido de devolução por incompatibilidade:** cria contenção, reordenação e loops sem progresso.
- **Paralelismo adaptativo invisível:** torna o ambiente qualificado irreproduzível e pode alterar comportamento numérico.
- **`LISTEN/NOTIFY` como garantia da fila:** notificações são transitórias; sua perda não pode suspender jobs duráveis.
- **Telemetria como auditoria:** sampling, retenção e falhas do exporter não satisfazem imutabilidade ou evidência de domínio.
- **Marcar cancelado na requisição:** confunde intenção com término real e pode publicar estado falso enquanto o trabalho ainda executa.
- **Publicar arquivo antes do vínculo transacional:** permite artefato parcial ou órfão parecer oficial.
- **Migração automática no boot:** compartilha privilégio, admite corrida entre réplicas e impede separar falha de schema de falha de aplicação.

## Consequências

- O estado-alvo continua um monólito modular, mas com limites operacionais independentes e escaláveis.
- Perfis de worker isolam recursos sem duplicar domínio, fila, protocolo ou linguagem.
- Least privilege fica verificável por processo, e o migrador não amplia o poder da API ou do worker.
- A configuração de produção e o paralelismo tornam-se artefatos versionados do release e da qualificação.
- Recuperação depende do PostgreSQL, de operações idempotentes e de leases, não de memória local ou fallback silencioso.
- Readiness deixa de significar “toda integração imaginável está disponível” e passa a responder pelo perfil efetivamente anunciado.
- A implantação precisa coordenar imagens, configuração, budgets e migração one-shot do mesmo commit, mantendo provas locais de Windows e Linux/Docker.

## Limites e decisões posteriores

Esta ADR não define:

- compatibilidade concreta de cada mudança de schema e a leitura dos registros históricos;
- fronteira final da montagem documental e dos adapters Gotenberg, LibreOffice e veraPDF;
- valores de cada gate, orçamento e janela de shadow de um release real;
- ordem das verticais e retirada de NestJS, Python ou do runner anterior;
- promoção de qualquer build Rust a `qualified` ou `authoritative`.

Essas decisões permanecem nos tickets próprios do mapa [Migrar o AIMOB para TypeScript + Rust + PostgreSQL com paridade linear](https://github.com/ale-arc/aimob-privado/issues/421).
