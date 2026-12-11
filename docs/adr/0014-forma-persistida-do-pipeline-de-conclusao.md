# ADR 0014: a forma persistida do pipeline de conclusão

- Status: Accepted
- Data: 2026-08-14
- Escopo: AIMOB Urbano, os acervos do pipeline de conclusão e o pacote documental publicado

## Contexto

A [#316](https://github.com/ale-arc/aimob-privado/issues/316) fez o pacote documental publicado
virar estado consultável da organização. O registro existe, responde por HTTP e sabe
dizer quem o sustenta — e some no restart, porque `ConclusionPipelineService` guarda os
oito acervos em memória de processo, mais um nono campo que lembra o que já foi relatado.

O que a perda custa não é uniforme. Um manifesto perdido leva junto a assinatura que
prova a autoria sobre os hashes dele; um pacote publicado perdido leva a única resposta
sobre o que a organização distribuiu e sob que responsabilidade técnica. A ADR 0003 chama
esses registros de imutáveis, e a ADR 0005 §10 diz que a conclusão não depende de
projeção eventualmente consistente para validar o manifesto — as duas descrevem um estado
que hoje não existe fora do processo.

Sete dos oito acervos já têm tabela, e nenhuma delas foi alcançada por código: as migrações
[029](../../infra/database/migrations/029_conclusion_manifests.sql),
[031](../../infra/database/migrations/031_manifest_signature_art_rrt.sql) e
[032](../../infra/database/migrations/032_independent_professional_reviews.sql) as
criaram junto das issues #29, #31 e #32, e o serviço que deveria escrevê-las nasceu em
memória. É a mesma situação que a migração 057 encontrou na onda operacional: tabelas
escritas antes de qualquer código as alcançar, com identidades mais estreitas do que o
domínio que hoje precisa entrar nelas. Decidir antes de implementar existe para que a
divergência apareça agora, e não como recusa do banco no meio da fatia vertical.

Esta decisão fixa a forma. A implementação é a
[#334](https://github.com/ale-arc/aimob-privado/issues/334), que esta issue bloqueia. A decisão
foi tomada na issue [Decidir a forma persistida do pipeline de
conclusão](https://github.com/ale-arc/aimob-privado/issues/332).

## Decisão

### 1. Os acervos, seu dono e sua forma

São os oito acervos que a issue enumera, mais a memória do relato que a §5 decide. O
pacote publicado ocupa duas tabelas, pela razão que a §4 dá — o ato e os vínculos que cada
publicação conferiu —, e por isso a lista tem dez linhas para nove acervos.

O dono de todos é `ProfessionalAppraisal`, na acepção da ADR 0005 §2. `conclusion-pipeline/`
é o diretório onde essa posse hoje mora; mover o código para `professional-appraisals/` é
a migração incremental que a §11 já prevê e não é escopo desta decisão. O que a decisão
declara é que nenhum outro módulo escreve ou consulta estas tabelas: quem precisar delas
usa a interface publicada, como a ADR 0005 §10 exige. O pacote publicado e a memória do
relato são acréscimos ao ownership da §2, registrados na [Emenda
5](0005-target-architecture-deep-modules-and-seams.md#emenda-5--o-pacote-documental-publicado-e-a-memória-do-relato-pertencem-à-conclusão-2026-08-14-332).

| Acervo | Tabela | Chave primária | Unicidade adicional | Append-only |
| --- | --- | --- | --- | --- |
| Conclusão preparada | `prepared_conclusions` (029) | `id` | `(organization_id, appraisal_id, subject_id, revision)`; `(organization_id, id)` | sim |
| Manifesto | `conclusion_manifests` (029) | `id` | `(organization_id, appraisal_id, subject_id, revision)`; `(organization_id, manifest_hash)`; `(organization_id, id)` | não — ver §3 |
| Assinatura | `manifest_signature_events` (029/031) | `id`, derivado do selo | `(organization_id, signature_hash)` | sim |
| Vínculo de ART/RRT ao manifesto | `art_rrt_manifest_bindings` (031) | `id`, derivado do selo | `(organization_id, binding_hash)`; `(organization_id, id)` | sim |
| Revisão profissional independente | `independent_professional_reviews` (032) | `id`, derivado do selo | `(organization_id, review_hash)` | sim |
| Revisão de conformidade | `manifest_review_events` (029) | `id`, derivado de `(organização, manifesto, revisor, reviewedAt)` | — | sim |
| Supersessão | `manifest_supersession_records` (029) | `id` | `(organization_id, predecessor_manifest_id)` | sim |
| Pacote publicado | `published_manifest_bundles` **nova** | `(organization_id, manifest_id)` | `(organization_id, id)` | sim — ver §4 |
| Vínculos conferidos na publicação | `published_bundle_art_rrt_bindings` **nova** | `(organization_id, manifest_id, binding_id)` | — | sim — ver §4 |
| Sustentação já relatada | `published_bundle_reported_support` **nova** | `(organization_id, manifest_id)` | — | **não** — ver §5 |

A chave primária é o portão da identidade da linha; a unicidade adicional é o que o banco
impede além dela. Os quatro selos hoje são únicos na tabela inteira, e passam a ser únicos
por organização: o selo é a identidade do conteúdo dentro de quem o gerou, e entre
organizações a unicidade só acopla quem não deveria se encontrar — é a mesma correção que
a migração 057 fez em `report_exchange_packages`. O `UNIQUE (organization_id, id)` aparece
nas três tabelas que são alvo de chave estrangeira, pela razão da §6.

`art_rrt_manifest_bindings` (031) e `art_rrt_bindings` (030) são tabelas distintas de
donos distintos, e a semelhança do nome é armadilha: a segunda pertence a
`ProfessionalIdentity` e amarra a ART/RRT ao caso; a primeira pertence à conclusão e a
amarra à versão exata do laudo e do manifesto.

### 2. A identidade de um evento carrega o instante em que ele aconteceu, e não uma segunda leitura do relógio

Os identificadores da conclusão preparada, do manifesto e da supersessão já são derivados
de valores do domínio, e não de leitura de relógio; ficam como estão. O da supersessão
nomeia o par predecessor-sucessor enquanto sua unicidade recai só sobre o predecessor, e é
de propósito: quem impede o segundo sucessor é a restrição, não o nome. Os quatro eventos
restantes embutem `Date.now()` — uma leitura de
relógio independente daquela que produziu o `signedAt`, o `boundAt` ou o `reviewedAt`
gravado na mesma linha. O defeito não é o instante estar na identidade: um segundo
parecer do mesmo revisor sobre o mesmo manifesto é um segundo ato, e a identidade tem de
admiti-lo. O defeito é a identidade poder dizer um instante e a linha dizer outro.

1. **Onde há selo, o selo é a identidade.** `signatureHash`, `bindingHash` e `reviewHash`
   já cobrem organização, manifesto, quem praticou o ato e o instante — a coordenada
   inteira está dentro deles. O `id` do contrato passa a ser derivado do selo, e com isso a
   chave primária e a unicidade do selo passam a dizer o mesmo fato — o que o banco impede
   é um só: o ato idêntico registrado duas vezes. A redundância fica porque o contrato
   carrega as duas colunas, e não porque sejam duas regras. Duas assinaturas do mesmo
   signatário em instantes diferentes continuam sendo dois eventos, porque o selo cobre o
   instante.
2. **Onde não há selo, a identidade é a coordenada mais o instante da própria linha.** A
   revisão de conformidade é o único dos quatro sem hash de conteúdo, e o `id` passa a
   derivar de `(organização, manifesto, revisor, reviewedAt)`. Ela não ganha selo agora
   porque nada a referencia por hash: nem o manifesto aponta para ela, nem a
   elegibilidade da publicação a lê. Se algum dia ela virar insumo de um gate, o selo vem
   antes — um gate sobre evidência não selada é referência sem hash verificável, que a
   ADR 0003 já recusa.

### 3. O manifesto é imutável exceto na supersessão, e a precondição viaja junto da escrita

O manifesto admite exatamente uma mutação: `status` de `active` para `superseded`, e
`superseded_by` de nulo para o registro do sucessor. Nenhuma outra coluna se move, e
`manifestHash` em particular nunca muda — é sobre ele que a assinatura, o vínculo e a
revisão foram selados.

A supersessão é o evento; a mutação do manifesto é a materialização dela. As duas são
gravadas na mesma transação, que é interna ao módulo e portanto permitida pela ADR 0005
§10. Materializar em vez de derivar tem razão declarada: a elegibilidade da publicação lê
`status` a cada ato, e a ADR 0005 §10 proíbe que o fechamento profissional dependa de
projeção eventualmente consistente.

Seguindo a ADR 0013, a decisão não é lida e depois escrita:

- `UNIQUE (organization_id, predecessor_manifest_id)` no registro de supersessão é o
  portão. O `INSERT` que colide é a recusa "este predecessor já foi superseded",
  hoje derivada de uma leitura anterior.
- O `UPDATE` do manifesto carrega `WHERE status = 'active'` e toca apenas as duas colunas
  de que é dono. Reafirmar coluna alheia a partir de leitura própria é o que a ADR 0013 §2
  proíbe.
- O que uma restrição não expressa continua no serviço: o ciclo entre dois manifestos é
  recusado por leitura, e ciclos mais longos não são recusados hoje nem passam a ser.
  Registrar o limite é o que impede que a restrição seja lida como garantia maior do que é.

Um gatilho recusa qualquer `UPDATE` que alcance outra coluna, e qualquer `DELETE`. As
demais tabelas append-only recusam `UPDATE` e `DELETE` inteiros, pelo par gatilho mais
`REVOKE UPDATE` que a migração 054 já usa: a imutabilidade é privilégio negado, e não
apenas gatilho que dispara.

### 4. O pacote publicado é append-only, e a republicação acrescenta vínculo sem reescrever o ato

Publicar de novo o mesmo manifesto não reescreve quem o distribuiu nem quando — o pacote
saiu no primeiro ato, e quem o recebeu recebeu-o então. O que a repetição acrescenta são
os vínculos de ART/RRT conferidos agora. Hoje isso é uma leitura seguida de uma
sobrescrita que preserva dois campos por cópia; persistido, vira duas tabelas e nenhuma
sobrescrita:

- `published_manifest_bundles` guarda o ato: quem publicou, quando, e as referências ao
  manifesto. É chaveada por `(organization_id, manifest_id)` — um pacote por manifesto,
  que é o que o identificador determinístico já dizia. `INSERT … ON CONFLICT DO NOTHING`
  é a republicação; a linha existente é o primeiro ato, e ele vence por não ser tocado.
- `published_bundle_art_rrt_bindings` guarda os vínculos que cada publicação conferiu, um
  por linha, com chave estrangeira para o vínculo selado. `INSERT … ON CONFLICT DO NOTHING`
  acrescenta os novos e ignora os repetidos.

O acervo dos vínculos conferidos é guardado, e não derivado, de propósito. `findManifestArtRrtBindings`
sobre as linhas de agora devolveria também o vínculo criado depois da última publicação, e
esse não é responsabilidade que o pacote afirma: é a republicação que o confere. Guardar o
elo, e não uma cópia dos campos, é o que impede as duas descrições de divergirem — o que a
superfície mostra vem do próprio vínculo, que é imutável.

O elo só cresce: os vínculos nunca são apagados, e o filtro que os seleciona compara
`manifestId`, `manifestHash` e `reportContentHash`, que não mudam. Não há o que remover, e
por isso as duas tabelas são append-only sem exceção declarada.

**Como o pacote referencia o manifesto que distribui.** Por chave estrangeira composta
`(organization_id, manifest_id)` — que linha — e por `manifest_hash` e `report_content_hash`
gravados ao lado — que conteúdo. As duas metades são exigidas: a ADR 0003 diz que
referências carregam identificador e hash, e o `CONTEXT.md` diz que o selo é conferido na
leitura, nunca presumido.

**O que acontece quando o manifesto é superseded.** Nada na referência. A linha do
manifesto não é apagada, o `id` não muda e o `manifestHash` não muda — só `status` e
`superseded_by` se movem (§3). A chave estrangeira continua válida e os dois selos
continuam conferindo. O pacote continua publicado: superseder afirma que outro laudo
superou aquele, e não que o pacote nunca deveria ter saído; quem o recebeu já o recebeu.
Publicar um manifesto já superseded continua recusado no portão, onde `verifyManifestPublicationEligibility`
exige `status === 'active'`.

Se a superfície conta ao leitor que o manifesto foi superseded, isso é derivado por junção
na leitura, e nunca copiado para dentro do pacote. Um estado copiado seria verdade sobre o
instante em que alguém o escreveu, e envelheceria exatamente quando importa — é a mesma
razão pela qual a sustentação não é campo do pacote.

### 5. A sustentação já relatada é memória do relato, e não evidência dele

`published_bundle_reported_support` guarda uma linha por pacote com a última sustentação
relatada. É a única tabela desta decisão que admite atualização, e admite porque não é
história: é a marca que impede o relato de virar repetição. A história é a trilha de
auditoria, que é append-only e registra cada mudança com dono, motivo e o que mudou.

Por que não é coluna do pacote: o pacote é append-only, e uma coluna que se reescreve
dentro dele faria da imutabilidade uma afirmação que a tabela não sustenta — o gatilho que
recusa a reescrita teria de abrir exceção justamente para o campo que envelhece.

Por que não é derivada da auditoria: a trilha pertence ao dossiê, alcançada pelo
`DOSSIER_REPOSITORY`, e reconstruir
"o que eu já disse" a partir dela seria o consumidor remontando regra sobre o estado de
outro módulo — o que a Emenda 2 da ADR 0005 recusa — e seria uma leitura por recência, que
a ADR 0003 recusa para o que o domínio decide.

A gravação da memória não é atômica com a da trilha, porque a trilha é de outro módulo e a
ADR 0005 recusa transação distribuída de mutação. A ordem é declarada: **a trilha primeiro,
a memória depois.** Uma falha entre as duas faz a verificação seguinte relatar de novo a
mesma mudança — ruído que se corrige sozinho. A ordem inversa faria a memória afirmar que
algo foi relatado quando não foi, e o desamparo ficaria em silêncio permanente. Entre
repetir e calar, repete-se.

### 6. Nenhuma linha nomeia linha de outra organização

Toda referência interna ao pipeline é chave estrangeira composta sobre
`(organization_id, …)`, e as três tabelas que são alvo — `prepared_conclusions`,
`conclusion_manifests` e `art_rrt_manifest_bindings`, esta última porque a §4 faz o elo do
pacote apontar para o vínculo selado — ganham `UNIQUE (organization_id, id)` para
sustentá-la. As chaves
estrangeiras de hoje apontam só para `id`, e a verificação de integridade referencial não
passa pela RLS: hoje o isolamento é o serviço lembrar de resolver o manifesto pela
organização da sessão, não algo que o banco impeça.

É o primeiro invariante da ADR 0003 §4 escrito no esquema. Não é hipótese remota que se
fecha: é a mesma decisão que a migração 057 tomou para a onda operacional, e a razão é a
mesma — uma organização impedida de gravar por causa da linha de outra teria de receber
uma recusa que conta que a outra existe.

`institutional_approvals` (034) referencia `conclusion_manifests(id)` e pertence à
governança, que também guarda estado em memória. A chave estrangeira dela continua como
está; alargá-la é decisão do dono daquela tabela, e o `UNIQUE (organization_id, id)` que
esta decisão acrescenta não a invalida.

### 7. A migração

Uma migração nova, no próximo número livre do manifesto no momento em que a #334 abrir o
PR — conferido contra os PRs abertos, não contra o `main` local. A 036 continua reservada
(ADR 0009), e a versão de uma migração é identidade imutável: as 029, 031 e 032 não são
renumeradas nem reescritas. A migração nova:

- cria as três tabelas que a §4 e a §5 decidem;
- reescopa por organização os quatro selos únicos, e acrescenta `UNIQUE (organization_id, id)`
  às três tabelas que são alvo de chave estrangeira;
- troca as chaves estrangeiras internas do pipeline pelas compostas da §6;
- instala os gatilhos de imutabilidade e revoga o `UPDATE` das tabelas append-only, no par
  que a migração 054 já usa.

O que a §2 decide não entra nela: a identidade dos quatro eventos muda no código que a
cunha, e não no esquema — as colunas que a guardam e a unicidade que a sustenta continuam
as mesmas, e o que passa a valer é o valor gravado nelas. Nenhuma das sete tabelas
existentes tem linha em produção, e é por isso que nada disso exige backfill: até aqui,
nada em `apps/api/src` as alcançava.

## Alternativas consideradas e recusadas

**Renumerar ou reescrever as migrações 029, 031 e 032.** Recusada pela ADR 0009: versão de
migração é identidade imutável, e reescrever o arquivo aplicado quebraria o checksum
registrado no ledger de qualquer banco existente.

**Guardar a sustentação como coluna do pacote, atualizada a cada verificação.** É o defeito
que a #316 existe para corrigir, escrito no banco: a resposta viraria verdade sobre um
instante, e o pacote passaria a afirmar sustentação que ninguém refez. O `CONTEXT.md` já
diz que a sustentação não é campo do pacote.

**Derivar a sustentação já relatada da trilha de auditoria.** Recusada em §5: é leitura por
recência sobre o estado de outro módulo, com a regra remontada no consumidor.

**Uma linha nova de pacote publicado por ato de publicação, com o corrente sendo o último.**
Devolveria à leitura a seleção por recência que a ADR 0003 proíbe em toda a cadeia da
conclusão, e faria o pacote ter tantas identidades quantas republicações — quando o
domínio diz que ele é um só, publicado uma vez e reconferido depois.

**Derivar os vínculos do pacote por `findManifestArtRrtBindings` na leitura, sem tabela de
elo.** Faria um vínculo criado depois da publicação passar a sustentar o pacote sem que
nenhuma republicação o conferisse. A pergunta da sustentação incidiria sobre
responsabilidade que o pacote não afirma.

## Consequências

- Os oito acervos e a memória do relato passam a ter forma decidida antes de existir
  repositório, e as quatro tabelas de evento entram na #334 sabendo que a identidade das
  suas linhas muda. A alternativa era a colisão de chave primária entre dois eventos do
  mesmo milissegundo aparecer como falha de integração no meio da fatia vertical, que é o
  que a onda operacional viveu na 057.
- Duas assinaturas do mesmo signatário sobre o mesmo manifesto no mesmo milissegundo
  passam a ser uma. Hoje as duas entram na lista; o selo já as considerava o mesmo evento,
  e só não havia banco para dizê-lo.
- A chave estrangeira da revisão profissional independente para a conclusão preparada
  existe desde a 032 e nunca foi exercida, porque nada gravava a tabela. Persistir faz com
  que ela morda, e o serviço passa a ter de conferir a referência antes de gravar: hoje
  `submitIndependentReview` aceita a `preparedConclusionRef` do chamador sem resolvê-la, e
  a recusa viria do banco, no lugar errado e com a mensagem errada.
- **A sustentação não fica durável com esta decisão, e a #334 não pode fechar sozinha.**
  `assessPublishedBundleSupport` responde contra as credenciais de agora, e
  `ProfessionalIdentity` continua em memória — a tabela `verified_professional_identities`
  (030) existe e nenhum adaptador a alcança. Persistido o pacote e não as credenciais, o
  primeiro restart deixa a organização com pacotes que nenhuma identidade sustenta: a
  consulta os relata desamparados, e a primeira verificação de credencial emite
  `support_lapsed` para todos eles contra uma memória que dizia `supported`. O critério da
  #334 que exige a sustentação respondida depois do restart não é satisfazível enquanto
  isso valer. **A persistência de `ProfessionalIdentity` fica decidida como pré-condição da
  #334, e não como escopo dela.** Fundir as duas faria uma fatia atravessar dois módulos
  profundos de uma vez, contra a migração por fatias verticais verificadas da ADR 0005 §11;
  e a saída restante — persistir o pacote e deixar o relato mentir até a identidade chegar
  — é a que grava evidência falsa na trilha. O que falta lá é o adaptador atrás do port, é
  ticket próprio, e a #334 fica bloqueada por ele.
- A divergência registrada na Emenda 4 da ADR 0005 estreita e não fecha. Ela aceitava a
  notificação síncrona porque "a identidade profissional e o pipeline de conclusão guardam
  estado em memória, e não há commit para o qual ser posterior". Metade disso deixa de ser
  verdade; a outra metade é justamente a que a outbox exigiria, porque quem anuncia é
  `ProfessionalIdentity`.
- A prova de que o append-only e o isolamento valem no banco roda contra Postgres de
  verdade, em toda PR. A [#328](https://github.com/ale-arc/aimob-privado/issues/328) acabou de
  tirar essa restrição da onda operacional: o CI provisiona um banco descartável pelo
  runner do próprio repositório e reprova quando a suíte sai pulada do relatório — o que
  antes seria "declare que rodou local" agora é passo de CI. A
  [#329](https://github.com/ale-arc/aimob-privado/issues/329) estendeu o passo a toda suíte de
  integração: basta o sufixo `.integration.spec.ts` e o par único de URLs, sem script
  nem passo próprios por borda; `docs/verification/postgres-integration.md` descreve o
  padrão. A #334 herda isso como critério, e não como ressalva.

## Emendas

A §7 enumera o que a migração faz, e a implementação encontrou duas coisas que essa lista não
previa. Registrá-las aqui é o que impede que a §7 seja lida como tendo decidido o que não decidiu —
emendar não autoriza reescrever em silêncio, que é o que `docs/agents/domain.md` proíbe.

### Emenda 1 — o texto canônico do manifesto é `text`, e o parecer carrega o `assemblyHash` que selou (2026-08-15, #334)

**O conflito.** `conclusion_manifests.canonical_payload` nasceu `jsonb` na migração 029, e o
contrato guarda ali o **texto** canônico exato sobre o qual `manifestHash` é selado. `jsonb` não
guarda texto: ele reordena chaves e normaliza espaçamento, de modo que a leitura devolveria uma
cadeia diferente da que foi selada e o selo deixaria de conferir sobre a própria linha que ele
sela. A §7 não previu a conversão porque a §1 descreve o acervo pela chave, e não pelo tipo da
coluna.

**O que passa a valer.** A migração 067 converte a coluna para `text`, preservando o selo. É a
mesma razão pela qual o `CONTEXT.md` diz que o selo cobre o conteúdo e não a ordem em que as chaves
foram escritas: ordem é forma de armazenamento, e aqui o armazenamento estava impondo a sua.

**O segundo achado.** `independent_professional_reviews` (032) não tinha coluna para o
`assemblyHash` da `preparedConclusionRef`, que `reviewHash` cobre. Sem ela o parecer não se
reconstrói e o selo não confere na leitura. A 067 acrescenta
`prepared_conclusion_assembly_hash char(64)`. É o mesmo defeito que a §1 já reconhecia nas sete
tabelas escritas antes de qualquer código as alcançar — só não estava na lista.

**Alcance.** Nenhuma linha em produção precede a mudança (§7), e por isso nada disso exige backfill.

### Emenda 2 — o selo é conferido na leitura, e o cálculo do selo do manifesto não depende do que o chamador traz a mais (2026-08-15, #334)

**O conflito.** Persistir criou uma leitura que antes não existia: o pipeline em memória devolvia o
objeto que ele mesmo guardara, e não havia conteúdo voltando de armazenamento para conferir. O
`CONTEXT.md` é explícito em "Selo" — quem lê recalcula o hash do que leu e compara com o selo
gravado, e conteúdo que não corresponde é recusado, jamais devolvido. A ADR 0014 não mencionava a
conferência porque a obrigação nasce com a persistência que ela decide.

**O que passa a valer.** Os cinco acervos selados — conclusão preparada, manifesto, assinatura,
vínculo de ART/RRT e parecer independente — recalculam o selo na leitura e recusam a linha que não
corresponde. A recusa é falha alta e não achado: estas linhas nascem sob o protocolo corrente, de
modo que aqui não há selo superado a distinguir de adulteração.

**O que a conferência revelou.** `calculateConclusionManifestHash` selava o objeto recebido inteiro,
e não os campos um a um como os quatro selos irmãos. Enquanto o único chamador montava exatamente a
carga esperada, os dois coincidiam; conferir na leitura — onde o manifesto inteiro está em mãos —
fez a diferença aparecer. A função passa a listar os campos, e o selo continua sem cobrir `status` e
`supersededBy`, que são as duas colunas que a supersessão move (§3): um selo que as cobrisse
recusaria todo manifesto superseded como adulterado.
