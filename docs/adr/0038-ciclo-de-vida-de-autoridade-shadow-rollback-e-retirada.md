# ADR 0038: ciclo de vida de autoridade, shadow, rollback e retirada na migração Rust

- Status: Accepted; estratégia de migração incremental substituída pela [ADR 0040](0040-reconstrucao-rust-supabase.md); topologia operada suspensa pela [ADR 0042](0042-arquitetura-offline-tauri-sqlite.md)
- Data: 2026-08-30
- Escopo: migração incremental de NestJS/Bun e Python para Rust, autoridade operacional, shadow, cutover, suspensão, rollback, janela de segurança e retirada

## Contexto

A [ADR 0032](0032-rust-como-runtime-alvo-do-backend-e-do-motor.md) tornou Rust o runtime-alvo de toda implementação server-side. A [ADR 0033](0033-protocolo-de-equivalencia-e-promocao-do-motor-rust.md) separou shadow, qualificação do motor e autoridade; a [ADR 0034](0034-topologia-de-execucao-e-isolamento-dos-executaveis-rust.md) definiu API, worker e migrador como processos distintos; a [ADR 0035](0035-preservacao-historica-e-compatibilidade-na-migracao-rust.md) exigiu autoridade única, fence persistido e evolução `expand -> backfill -> contract`; a [ADR 0036](0036-fronteira-documental-rust-e-adapters-externos.md) cercou a produção e o selamento documental; e a [ADR 0037](0037-gates-locais-e-prontidao-da-migracao-rust.md) definiu a evidência técnica que antecede qualquer promoção.

Faltava um protocolo operacional comum para mover autoridade sem confundir presença, release, qualificação e poder de produzir fatos. Os controles atuais não satisfazem esse papel: `linear-migration-shadow` recebe comparações calculadas pelo chamador em vez de executar duas implementações isoladas; `executeRollback` registra intenção e auditoria sem realizar a troca; o overlay Bun para Node recupera o mesmo host NestJS, não a autoridade entre implementações; e worker e migrador legados não distinguem gerações concorrentes por um fence comum.

A decisão foi confirmada em sessão HITL de wayfinding em [Definir shadow, promoção, rollback e retirada dos runtimes antigos](https://github.com/ale-arc/aimob-privado/issues/432). Ela especifica o lifecycle e seus invariantes. Não promove runtime, não executa corte ou rollback e não escolhe a ordem das ondas.

## Decisão

### 1. Autoridade pertence a escopos estáveis e não sobrepostos

Um `AuthorityScope` identifica, por ambiente e vertical ou capacidade, a menor fronteira na qual existe exatamente uma autoridade oficial. Escopos que não podem mudar sem violar integridade formam um `CutoverGroup`; todos os seus epochs mudam numa única decisão atômica.

Não há divisão aleatória, percentual ou por requisição dentro de um escopo. Uma coorte de tenant só poderá ser tratada como escopo futuro se isolamento de dados, efeitos, filas e contratos demonstrar que ela constitui fronteira independente; não é fallback nem experimento implícito.

Uma onda pode conter vários `CutoverGroup`s. Eles só avançam separadamente quando o DAG de dependências comprova sua independência; cada grupo conserva transição e receipt próprios, e a onda só termina quando todos alcançam a etapa final que ela declarou. Falha em um grupo bloqueia a conclusão da onda, sem desfazer automaticamente a autoridade de outro grupo comprovadamente independente.

O vocabulário operacional permanece separado do assurance:

- `qualification_evidence_complete` é um fato técnico da lane local;
- `qualified` conserva o significado específico do motor;
- vereditos de API, documentos, dados, segurança e demais domínios permanecem nomeados por seus proprietários;
- `promotion_ready` compõe evidências e vereditos correntes;
- `DeploymentAuthorization` permite que o build exato seja implantado e execute somente nos modos não autoritativos declarados; é anterior e mais estreita que o release operacional e não estabelece `released`;
- `released` registra a autorização operacional separada para usar a versão aprovada no ambiente e escopo; pode integrar o mesmo ato institucional da ativação, mas permanece um predicado distinto;
- `AuthorityActivation` é o único ato que lhe concede autoridade.

Presença, tráfego, health, release ou implantação não inferem ativação.

### 2. O lifecycle é controlado fora dos runtimes substituídos

Promoção, suspensão, recuperação, rollback e retirada são executados por um controlador operacional externo aos runtimes candidatos e predecessores. O controlador inicial será um CLI ou reconciliador one-shot do produto `aimob-lifecycle`, com principal operacional próprio; ele não serve tráfego tenant-scoped e nenhum runtime promove ou aposenta a si mesmo.

PostgreSQL conserva intenção, lease, fase, chave de idempotência, estado observado e receipts. O controlador reconcilia router, processos e registros de autoridade e só declara uma ação concluída depois de readback. Perder a resposta não autoriza repetir uma operação de compare-and-swap nem avançar outro epoch.

Papéis permanecem segregados:

1. implementador identifica o candidato e seus limites;
2. validador independente julga a evidência aplicável;
3. profissional habilitado julga a semântica profissional quando exigida;
4. autoridade institucional autoriza implantação, release operacional, ativação e retirada nos poderes registrados;
5. executor operacional aplica somente o manifesto exato;
6. uma identidade registrada como `IncidentAuthority` pode suspender e invocar um envelope previamente autorizado, mas não trocar alvo, dispensar gates ou criar fallback automático; estar de plantão, sozinho, não concede esse poder.

Administrador de tenant não possui, por esse papel, autoridade para alterar runtime global ou de outro escopo da plataforma.

### 3. Shadow admite o build exato e nunca produz efeito oficial

Antes de receber dados reais, o build candidato precisa de `ShadowAdmissionStatement` assinado que vincule contratos, isolamento de efeitos, identidade sem escrita oficial, proteção de dados, segurança, quotas, retenção, smoke e kill switch. Mudança material invalida a admissão aplicável.

O runtime oficial publica por outbox um comando ou snapshot canônico selado. O shadow o consome assincronamente sob fila, namespace, identidade, armazenamento endereçado por conteúdo e sinks separados, incapazes de criar fatos, jobs, outbox, documentos, referências ou efeitos oficiais. Saturação não aumenta a latência oficial nem descarta evidência silenciosamente: torna-se lacuna observável.

Cada escopo possui `ShadowPlan` pré-registrado. Cobertura de mutações, números e documentos é 100% por padrão; amostragem só é aceita quando necessária, de modo determinístico e estratificado. O ledger conta ao menos elegíveis, selecionados, executados, comparados, divergentes, atrasados, perdidos e excluídos. “Zero divergências” sem denominador íntegro não é evidência.

Divergências são tipadas como contrato, identidade, decisão, RLS/autorização, integridade, numérica ou infraestrutura de comparação. Contrato, identidade, decisão, RLS e integridade bloqueiam; grandeza numérica segue a política congelada e também bloqueia quando muda decisão; falha do comparador permanece inconclusiva. Não há waiver. Correção produz build, admissão e repetição aplicável novos. Defeito do predecessor não qualifica candidato ainda não comprovado.

Cada divergência possui caso imutável e responsável independente conforme a classe. O encerramento referencia evidência corretiva e novo bundle; o implementador não encerra sozinho a divergência que produziu.

O shadow só termina por `ShadowExitDecision` assinado por validador independente competente para a classe, nunca pelo implementador sozinho. A decisão liga o hash do `ShadowAdmissionStatement` exato ao build, escopo, plano, high-water mark, denominadores, estratos, divergências e prova de não interferência correspondentes. Antes do corte, todo delta posterior ao high-water mark é reconciliado. Mudança material ou nova divergência bloqueante torna a decisão stale. Sair do shadow não ativa autoridade.

### 4. Registry, identidades e enforcement tornam a autoridade verificável

Um registry durável no PostgreSQL conserva, por `AuthorityScope`, estado e epoch monotônico. Para um `CutoverGroup`, o fence é o vetor ordenado desses epochs, indexado por scope. Transições de grupo nunca operam um epoch escalar: avançam atomicamente cada componente aplicável, e a notação `V+1` usada nesta ADR significa incremento componente a componente. O router e seus caches são projeções; não são a autoridade. Cada geração e classe de runtime possui principal técnico distinto, e o banco deriva a identidade de credencial verificada, como `session_user`, nunca apenas de campo, GUC ou configuração autodeclarados pelo cliente.

Um registro de instâncias vincula `instanceId`, digest, classe, capacidades, epoch, configuração efetiva, heartbeat e estado `ready` ou `draining`. Perder a prova corrente de autoridade fecha o effect gate. Durante a janela, credenciais do predecessor ficam fence-blocked e recuperáveis somente pelo controlador; retirement as revoga.

O protocolo comum é aplicado conforme a superfície:

- writes HTTP conferem principal, scope e epoch na mesma transação do fato e de sua outbox;
- leitura HTTP só muda separadamente quando constitui scope comprovadamente independente;
- enqueue sela scope, grupo, epoch de origem, classe, schema, perfil e capacidades exigidas;
- worker confere autoridade e compatibilidade no claim, heartbeat, conclusão, outbox e selamento; tentativa stale não marca nem falha terminal;
- job enfileirado não é reserializado ou rebound em silêncio; migração exige ato explícito, idempotente e qualificado;
- migrador é one-shot, assinado, usa advisory lock e só ensaia em banco clone ou descartável.

### 5. Cutover é uma máquina persistida, idempotente e atômica

Uma tentativa possui ID idempotente, lock exclusivo, epochs esperados, digests, configuração, statements e manifests exatos. Ela percorre:

```text
prepared
-> freezing
-> drained
-> authority_activated
-> post_activation_verified
-> observing
```

Ao entrar em transição, novos comandos mutáveis do scope recebem `503 AUTHORITY_TRANSITION` com `Retry-After`; não são proxyados ao predecessor ou candidato. Leituras podem continuar apenas quando sua segurança e independência estiverem declaradas.

O grupo interrompe enqueue e novos claims, drena requisições e leases ativos e preserva jobs queued somente se o sucessor comprovar suporte exato ao schema, tipo e perfil. Job `legacy-only` precisa terminar ou receber cancelamento legítimo. Exceder o deadline aborta o corte planejado; não força transferência de execução em memória.

Imediatamente antes da ativação, o controlador revalida hashes, assinaturas, signatários, freshness, fence, compatibilidade de rollback e qualquer `notAfter`. A ativação usa uma única operação atômica de compare-and-swap no PostgreSQL para todos os scopes do `CutoverGroup`: todos avançam ou nenhum. Migração de schema não acontece dentro dessa operação.

Falha antes do compare-and-swap aborta a tentativa, sai do maintenance mode e preserva a autoridade predecessora. Falha ou crash depois dele não desfaz a autoridade persistida: readback prova o sucessor e a reconciliação termina a verificação ou suspende o grupo. Toda tentativa, inclusive abortada, produz `CutoverReceipt` imutável com epochs, builds, manifests, assinaturas, drenagem, filas, high-water marks, rollback target e fase da falha.

### 6. Evidência durável governa a janela de segurança

O `CutoverManifest` e o `CutoverReceipt` vinculam build, imagens, configuração, bundles, shadow ledger, snapshot de drenagem, authority rows, compatibilidade e envelope exatos. O evidence plane durável registra authority/epoch, rejeições stale, requisições em drenagem, leases, fila por schema/tipo/perfil, idempotência, outbox lag, falhas de RLS, transições terminais, artefatos e seus hashes, disponibilidade e high-water marks.

OTLP é telemetria auxiliar: sua perda alerta, mas não cria sucesso ou rollback. Perder ledger, auditoria, fence, autoridade legível ou denominadores bloqueia promoção; durante a janela, pausa a contagem; depois da ativação, incapacidade de provar autoridade ou integridade suspende o grupo.

A janela de segurança termina por conjunção pré-registrada, nunca somente por calendário: tempo mínimo de observação saudável, volume real, estratos obrigatórios, ausência de incidente ou divergência bloqueante e rehearsal corrente do predecessor. Valores derivam de baseline medida e ficam congelados antes do corte. Valor ausente deixa o manifesto `blocked`; não recebe default. Mudança material, nova ativação, suspensão, rollback ou divergência bloqueante reinicia a janela do alcance afetado. Interrupção transitória não material pausa e exige renovar gates operacionais antes de retomar.

### 7. O predecessor é retorno cercado, não segunda autoridade

`rollback_eligible` é um predicado derivado e reavaliado sobre imagem, configuração, schema, piso de escrita, contratos, credenciais, evidência corrente, leitura dos dados, health, rehearsal e consistência do grupo. Dimensão desconhecida ou vencida torna o predicado falso.

O `RollbackCompatibilityManifest` cobre semanticamente schemas, enums, defaults, precisão, fatos, contratos HTTP, payloads de jobs, idempotência, outbox, auditoria, RLS, perfis documentais, famílias de hash e toda forma que o sucessor possa escrever durante a janela. Conseguir fazer parse não basta. Enquanto houver rollback elegível, contração de schema e fato ilegível pelo predecessor são proibidos.

O predecessor permanece em uma configuração de standby pré-registrada que satisfaça o RTO medido, sem tráfego, claims ou poder de escrita. Enquanto for `rollback_eligible`, executa reverse shadow sem efeitos sobre o fluxo declarado em `ReverseShadowPlan`. A cobertura é integral por padrão; amostragem só pode ser determinística, estratificada e pré-registrada no plano, com denominadores e lacunas no ledger.

O reverse shadow recebe a intenção canônica selada por outbox e usa principal não autoritativo, fila, namespace, armazenamento endereçado por conteúdo, quotas, ledger e sinks próprios. Ele nunca desfaz o fence das credenciais produtivas do predecessor nem cria fatos, jobs, documentos, referências ou efeitos oficiais. Perda de isolamento, cobertura ou ledger retira a prova corrente de elegibilidade. O predecessor continua referência diferencial, nunca oráculo ou segunda autoridade. O migrador é ensaiado somente em clone. Divergência do predecessor pode retirar sua elegibilidade sem condenar automaticamente o sucessor; dúvida sobre o fato oficial segue os gatilhos de suspensão.

### 8. Suspensão é fail-closed e não escolhe sucessor

Interlocks objetivos e pré-registrados podem fechar effects imediatamente diante de violação de RLS, integridade, fence, efeito oficial duplicado ou outra falha crítica. Eles não escolhem nem ativam predecessor.

`suspended` é estado persistido do `CutoverGroup`: a suspensão avança atomicamente cada componente do vetor de epochs e deixa o grupo sem autoridade de mutação. Claims, commits terminais, outbox, selamentos e novos comandos são recusados. Leituras só permanecem por política explícita. Se PostgreSQL estiver indisponível, cada processo fecha localmente seu effect gate porque não consegue provar autoridade, mas não inventa mudança persistida de epoch.

O fechamento imediato do effect gate não substitui a trilha durável. Uma `SuspensionDecision` pré-registrada ou assinada vincula chave de idempotência, trigger, ator ou interlock identificado, grupo, lineage predecessora, vetor esperado, escopo afetado e evidência observada. O controlador persiste a suspensão por compare-and-swap do vetor e emite `SuspensionReceipt` com decisão, executor, vetores antes e depois, high-water marks, snapshot de requisições, leases, filas e efeitos, resultado do compare-and-swap, readback e causa. Somente resultado `applied` cria a posição `V+1` e liga o envelope; tentativa abortada não avança a lineage. Se PostgreSQL estiver indisponível, o gate permanece fechado e a tentativa fica pendente de reconciliação, sem receipt conclusivo inventado.

Não existe “desmarcar suspended”. As únicas recuperações, sempre com novo epoch, reconciliação, smoke e receipt, são:

1. reativar o mesmo build quando a causa foi exclusivamente externa, está sanada e a evidência permanece válida;
2. executar rollback pelo envelope exato;
3. recuperar forward para outro build Rust comprovado.

Defeito de código, RLS, integridade ou semântica impede reativar o mesmo build. Edição manual de dados, down migration, troca informal de router ou fallback automático não formam uma quarta saída.

Sem predecessor elegível ou envelope válido, o grupo permanece suspenso e aceita somente a política explícita de leituras seguras, até uma recuperação forward comprovada.

Reativação do mesmo build e recuperação forward exigem `RecoveryDecision` assinada que vincule causa e análise de impacto, alvo exato, evidências e gates correntes, plano de reconciliação, lineage e vetor esperados, smoke e executor permitido. Cada tentativa produz `RecoveryReceipt` com identidade, decisão, alvo, resultado do compare-and-swap, vetores antes e depois, reconciliação, smoke, readback e fase da falha. Somente receipt com resultado `applied` restabelece autoridade e pode armar novo `RollbackEnvelope`; tentativa abortada ou ainda inconclusiva não cria nova posição autoritativa. Rollback usa o envelope e o protocolo próprios da seção seguinte.

### 9. Rollback usa envelope imutável e linhagem única

O `RollbackEnvelope` é proposto e assinado antes da ativação e vincula grupo, predecessor, imagem, build, configuração, perfis, epochs esperados, `RollbackCompatibilityManifest`, validade, freshness do rehearsal, protocolo de drenagem e smoke, gatilhos e executor permitido. Somente o `CutoverReceipt` ou `RecoveryReceipt` exato que confirme o compare-and-swap da nova autoridade o arma e inaugura sua lineage; receipt de tentativa abortada não o arma. Ele percorre `proposed -> armed -> suspension_bound -> consumed`, podendo também terminar `revoked` ou `expired`. Refresh cria outro envelope e revoga o anterior; nunca o edita.

Rehearsal executa o predecessor em clone isolado sobre fatos representativos escritos pelo sucessor. Cápsula histórica não prova standby operacional. Falha, expiração ou incompatibilidade pausa a janela; se a elegibilidade não for restaurada dentro do deadline pré-registrado, o grupo é suspenso. Isso nunca transforma ausência de rollback em operação indefinida ou retirement antecipado.

Rollback é invocado explicitamente e percorre:

```text
validating
-> freezing
-> drained
-> rollback_epoch_activated
-> post_rollback_verified
```

Há uma tentativa ativa por grupo. Falha antes do compare-and-swap produz receipt de tentativa abortada e preserva o envelope como `suspension_bound`, ligado ao mesmo `SuspensionReceipt`, se ele continuar corrente. Sucesso dessa operação consome o envelope. Falha depois dela deixa o predecessor como autoridade registrada; a verificação termina ou o grupo volta a `suspended`. O antigo sucessor não vira automaticamente novo rollback target. Toda tentativa produz `RollbackReceipt`; nenhum health check executa rollback sozinho.

O `RollbackReceipt`, inclusive o de tentativa abortada, vincula ao menos trigger, envelope, `RollbackCompatibilityManifest`, vetores de epochs antes e depois, snapshot de drenagem, reconciliação, smoke, fase exata da falha e `casOutcome`. O resultado é `not_attempted`, `not_applied` ou `applied`, sempre comprovado por readback; uma tentativa cujo resultado ainda não pôde ser determinado permanece em reconciliação e não recebe receipt conclusivo. Somente `applied` cria a posição `V+2`. O receipt também preserva identidade da tentativa e do executor, hashes e assinaturas aplicáveis, para que a `TransitionLineage` seja verificável sem inferência por telemetria.

O envelope pertence a uma `TransitionLineage` imutável:

```text
CutoverReceipt ou RecoveryReceipt: autoridade no vetor V
-> SuspensionReceipt imediato: vetor V+1, suspendedFromEpochs = V
-> RollbackReceipt imediato: vetor V+2
```

A suspensão descendente liga atomicamente o envelope `armed` e o torna `suspension_bound`. Somente o rollback imediatamente seguinte pode consumi-lo. Retry da mesma suspensão ou rollback é idempotente e não avança outro epoch. Reativação, recuperação forward, novo cutover, nova suspensão ou qualquer transição intermediária revoga o envelope; a nova autoridade precisa armar outro. Envelope vencido, lineage divergente ou epoch inesperado mantém o grupo suspenso.

### 10. Rollback não rebobina fatos

Rollback muda somente a autoridade futura. Não restaura o banco para outro instante, apaga fato, reescreve audit trail, executa down migration corretiva ou deixa o predecessor sobrescrever resultados.

Quando um epoch pode ter produzido fatos defeituosos, um `AuthorityIncident` imutável delimita scopes, epochs, intervalo e high-water marks afetados. Os fatos originais permanecem auditáveis. Correção acontece por supersessão, nova revisão ou compensação formal do domínio, com reconciliação idempotente dos efeitos aplicáveis.

### 11. Retirement é terminal, em camadas e comprovado

São predicados distintos:

- `ScopeRetired`: um scope terminou sua janela e não admite retorno ao predecessor;
- `RuntimeOperationallyRetired`: nenhum scope, rollback, reverse shadow, claim, rota ou leitor operacional depende do runtime;
- `ArchivalCustodyActive`: leitores e cápsulas continuam isolados enquanto uma obrigação histórica depender deles.

O `CutoverGroup` percorre:

```text
retirement_authorized
-> retirement_in_progress
-> retired
```

`RetirementDecision` exige janela satisfeita, ausência de job ativo ou queued `legacy-only`, nenhum incidente ou divergência aberto, envelope aplicável identificado e ainda revogável, recuperação Rust comprovada e custódia histórica selada. A entrada persistida em `retirement_in_progress` revoga atomicamente esse envelope e constitui o ponto sem retorno: falha anterior preserva rollback; falha posterior retoma a retirada e não o restaura. O executor termina reverse shadow, revoga standby, rotas, claims e credenciais produtivas e prova ausência de processos elegíveis.

O `RetirementReceipt` do grupo só nasce depois dessas verificações. Ele vincula decisão, último vetor autoritativo, revogação do envelope, dependências inspecionadas, ações executadas, custódia aplicável e readback; então acrescenta `ScopeRetired` como posição terminal à `TransitionLineage` de cada scope do grupo. Um receipt abortado não estabelece esse predicado.

Se a história ainda exigir leitores ou cápsulas, um `ArchivalCustodyReceipt` referencia o plano de custódia, o inventário imutável, hashes, principal isolado de leitura, retenção e responsável institucional e estabelece `ArchivalCustodyActive`. Essa custódia pode ser selada antes da retirada e permanecer depois dela, mas nunca conserva principal produtivo, rota operacional ou autoridade. Seu encerramento e eventual eliminação exigem decisão jurídica ou institucional e receipt próprios.

Quando todos os scopes do runtime possuem `RetirementReceipt`, uma `RuntimeRetirementDecision` independente verifica que nenhum rollback, reverse shadow, claim, rota, processo, job ou leitor operacional ainda depende dele. O `RuntimeRetirementReceipt` referencia o conjunto completo de receipts de scope e o `ArchivalCustodyReceipt` corrente quando houver obrigação histórica, revoga os últimos poderes operacionais e estabelece `RuntimeOperationallyRetired`; não altera nem resume as lineages já encerradas.

Retirada é atômica no grupo; retirar scope isolado exige decomposição formal que prove independência. `retired` é terminal e reintroduzir o runtime exige nova admissão, qualificação e promoção. Exclusão de código, contração de schema, retirada de leitor e eliminação de cápsula são mudanças posteriores e separadas, apoiadas pelo receipt e pela política institucional ou jurídica aplicável.

### 12. Os mecanismos legados são substituídos, não reinterpretados

- `linear-migration-shadow` deixa de produzir evidência de promoção; seus checkpoints ficam congelados como história legada somente leitura e estados como `verified_cutover` ou `decommissioned` não se tornam autoridade do novo protocolo;
- `executeRollback` permanece registro histórico de uma intenção, nunca prova de troca executada, e é desativado quando o atuador verificável entrar;
- o overlay Bun para Node serve somente à recuperação do host NestJS remanescente e nunca a rollback da autoridade Rust;
- handlers Python são retirados por classe de job; o processo sai por último, quando nenhuma classe elegível restar;
- o migrador shell é substituído exclusivamente por `aimob-migrate`; durante a janela pode permanecer como artefato offline do predecessor, sem dual-run ou fallback silencioso.

Dados, auditoria, leitores e cápsulas seguem as ADRs 0035 e 0037. Ausência aparente de tráfego não prova substituição.

## Alternativas consideradas e recusadas

- **Duas autoridades, dual write ou divisão percentual por requisição:** tornam impossível provar qual runtime produziu o fato oficial e mascaram divergências.
- **Promoção por deployment, health ou resumo verde:** mistura presença e evidência com poder institucional.
- **Controlador dentro da API substituída:** torna a transição dependente do processo que pode estar indisponível ou sem autoridade.
- **Epoch autodeclarado e credenciais compartilhadas:** permitem que instância stale se apresente como autoridade.
- **Proxy ou failover automático ao predecessor:** transforma rollback em fallback silencioso e ignora compatibilidade dos fatos já escritos.
- **Down migration ou restore temporal como rollback cotidiano:** apagam fatos e efeitos produzidos depois do corte.
- **Dashboard como evidência autoritativa:** telemetria pode sofrer sampling, atraso ou perda e não substitui ledger, audit trail ou fence.
- **Retirar o binário ao aposentar o primeiro scope:** rompe rollback, leitores e custódia dos demais escopos.
- **Manter runtime antigo operacional por causa da história:** confunde custódia arquivística com autoridade produtiva.

## Consequências

- A primeira onda precisa implementar registry, epochs, principais por geração, instance registry, controlador externo, schemas dos manifests/statements/receipts, ledger shadow e adapters de enforcement antes do primeiro cutover.
- Cada corte terá indisponibilidade mutável delimitada e explícita em vez de disponibilidade aparente sustentada por duas autoridades.
- Compatibilidade de rollback limita temporariamente novas formas de escrita e posterga contrações de schema.
- Incidentes preservam os fatos originais e podem exigir correção profissional por supersessão.
- NestJS, Python e Bun server-side saem por scope e por classe, mas cápsulas históricas podem permanecer isoladas depois do fim operacional.
- Evidência incompleta, parâmetro ausente, lineage divergente ou identidade desconhecida bloqueiam; nunca recebem defaults otimistas.

## Limites e decisões posteriores

Esta ADR não define:

- inventário concreto dos `AuthorityScope`s e `CutoverGroup`s;
- ordem das ondas e calendário dos cortes;
- valores de duração, volume, lag, deadlines, RTO, RPO, SLO ou amostragem de cada scope;
- schemas, DDL, comandos e runbooks concretos;
- jobs, perfis, leitores, cápsulas e contrações alcançados por cada onda;
- retenção jurídica das cápsulas ou eliminação de evidência.

Esses itens pertencem aos manifests concretos e a [Definir a ordem das ondas de migração e a retirada de NestJS e Python](https://github.com/ale-arc/aimob-privado/issues/433). Esta ADR registra a política; não implementa controlador, tabela, script, runtime, shadow, promoção, rollback ou retirada.
