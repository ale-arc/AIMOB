# ADR 0011: amostra auditada por avaliação, biblioteca de mercado por organização

- Status: Accepted
- Data: 2026-08-13
- Escopo: amostra auditada da API (`apps/api/src/audited-sample/`)

## Contexto

A [#104](https://github.com/ale-arc/aimob-privado/issues/104) particionou a amostra auditada por organização. Dentro de uma organização, porém, todas as avaliações continuaram compartilhando uma amostra só: listar comparáveis, exportar em CSV ou JSON e congelar o snapshot recebiam a avaliação no caminho da requisição e a ignoravam, e a rota de criação recebia o identificador do avaliando sem que o serviço o usasse ([#113](https://github.com/ale-arc/aimob-privado/issues/113)).

Nas exportações a consequência é uma leitura larga demais. No congelamento ela é durável: o conjunto congelado é imutável, `calculateAuditedDatasetSnapshotHash` cobre esse conjunto e ele passa a ser a proveniência declarada de uma execução. Um avaliador com dois casos abertos congelava, para o primeiro, um conjunto que incluía os comparáveis do segundo.

O registro de comparável (`auditedMarketSampleRecordSchema`) não carrega nem a avaliação nem o avaliando; só o snapshot os carrega. Enquanto isso não mudar não há por onde filtrar: a fronteira precisa vir do armazenamento ou de uma mudança no contrato do registro.

## Decisão

### 1. A fronteira vem do armazenamento, não do contrato do registro

A amostra passa a ser indexada por organização e, dentro dela, por avaliação. Cada entrada do índice guarda o avaliando ao lado do registro, sem tocar no registro.

Três razões sustentam a escolha contra acrescentar `appraisalId` e `subjectId` ao contrato do comparável:

1. **O hash do snapshot cobre os elementos inteiros.** Campos novos no registro entram no conteúdo assinado, e todo snapshot já congelado deixaria de ser reproduzível a partir do próprio conteúdo. Trocar a proveniência declarada de execuções passadas é caro demais para resolver um filtro.
2. **O snapshot já nomeia o caso e o avaliando no topo.** Repetir os dois em cada elemento acrescentaria redundância dentro justamente do conteúdo que o hash protege.
3. **O comparável é uma observação de mercado, não uma entidade do caso.** `CONTEXT.md` já define a biblioteca de mercado como "o acervo organizacional de observações reutilizáveis"; gravar caso e avaliando dentro do registro contradiz essa reutilização.

A forma repete a da #104, o que mantém uma única maneira de delimitar a amostra. Como lá, leitura não cria partição: uma coordenada desconhecida enxerga a amostra vazia sem deixar rastro, porque tanto a organização quanto o caso chegam pela requisição e uma leitura não pode fazer o serviço crescer uma partição por identificador que lhe entregam.

### 2. Ler é do caso; congelar é do caso e do avaliando

- **Listar e exportar** devolvem a amostra de `(organização, avaliação)`, com todos os avaliandos do caso.
- **Congelar** monta o conjunto de `(organização, avaliação, avaliando)`.

O corte é assimétrico de propósito. Um caso pode conter vários avaliandos e a preparação da amostra é do caso — avaliandos irmãos são visíveis entre si para quem trabalha nele. O snapshot, por outro lado, já se declarava de um avaliando antes desta decisão: `auditedDatasetSnapshotSchema` tem um único `subjectId`, e `snapshotId` o carrega desde a #38. O que muda aqui não é a promessa do snapshot, e sim o conteúdo passar a corresponder a ela.

Decorre disso que o avaliando passa a ser **exigido** na criação do comparável, no lugar do padrão `'default'` que existia. Um comparável gravado sob um avaliando implícito sumiria do snapshot do avaliando real sem nenhum erro — falha silenciosa exatamente onde o resultado é imutável. Pela mesma razão, o avaliando declarado entra na trilha de auditoria do upsert, e um upsert que o troque registra também o anterior: remanejar um comparável entre avaliandos altera proveniência assinada por hash e não pode ser um movimento sem rastro.

#### Conflito com as ADRs 0003 e 0005

Duas decisões aceitas dizem que a amostra é compartilhável entre avaliandos do mesmo caso:

- [ADR 0003](0003-professional-appraisal-aggregate.md): "um caso com dois avaliandos produz duas unidades profissionais, **mesmo que compartilhe amostra ou execução**";
- [ADR 0005, §6](0005-target-architecture-deep-modules-and-seams.md): "Uma execução pode compartilhar amostra, ajuste, modelo e diagnósticos entre vários avaliandos. Sua saída, porém, produz um `MethodResultRef` imutável por `subjectPropertyId`".

O conflito é real e fica registrado em vez de silenciado. Ele é parcial, não total: as duas ADRs falam do trabalho comum — amostra, ajuste, modelo, diagnósticos — e do que a saída precisa distinguir. Nenhuma delas exige que **um mesmo objeto snapshot** sirva a vários avaliandos, e o contrato do snapshot já dizia o contrário.

O que esta decisão de fato estreita é a ergonomia do compartilhamento: uma observação comum a dois avaliandos precisa ser declarada para cada um, e passa então a integrar os dois snapshots. É a mesma semântica de cópia que a §3 descreve para a biblioteca, aplicada um nível abaixo. O custo — declarar duas vezes — é conhecido e cabe rever se o uso mostrar que pesa; a alternativa (congelar o caso inteiro) foi descartada porque devolveria ao snapshot de um avaliando os comparáveis do vizinho, que é exatamente o defeito que a [#113](https://github.com/ale-arc/aimob-privado/issues/113) existe para fechar.

### 3. A biblioteca institucional continua organizacional; entrar num caso é copiar

A biblioteca de mercado (`market_records`, em `apps/api/src/dossier/`) permanece com escopo de organização e não é afetada por esta decisão. Ela existe para ser reutilizável entre casos, e continua sendo.

A relação entre as duas é de **cópia, não de referência**: o que `CONTEXT.md` já declara — "O uso em um caso congela origem, conteúdo e hash; revisões posteriores da biblioteca não alteram a amostra histórica". O caminho existe hoje no rascunho: `MarketLibraryDrawer` lê `/api/v1/market-records`, converte por `marketRecordToElement` e substitui a amostra do rascunho daquele caso.

Escopar a amostra por avaliação, portanto, não retira reuso: o reuso mora na biblioteca; a amostra é o recorte congelável de um caso.

## Consequências

- Listar, exportar e congelar param de atravessar de uma avaliação para outra dentro da mesma organização, e o hash do snapshot cobre apenas o conjunto daquele caso e daquele avaliando.
- **A superfície HTTP muda.** `GET .../comparables` e `GET .../export/{csv,json}` passam a responder pela avaliação do caminho, e `POST .../comparables` exige `subjectId`. Um cliente que omitia o avaliando recebe `400` em vez de gravar num avaliando implícito. Hoje nenhum consumidor do produto chama essas rotas — o `web` monta a amostra pelo rascunho —, então a mudança não quebra jornada existente.
- **A criação passa a recusar query string desconhecida.** Exigir o avaliando pede um DTO em `@Query()`, e o `ValidationPipe` global roda com `forbidNonWhitelisted`, então um parâmetro não declarado devolve `400` nomeando-o — a mesma regra que o corpo já seguia. É o primeiro `@Query()` tipado do repositório; os demais controllers ainda leem parâmetro a parâmetro.
- **Nada dentro do conteúdo coberto pelo hash reconfere o avaliando.** O elemento congelado não nomeia o caso nem o avaliando (é o preço da opção 1), então a correspondência entre o conjunto e o `subjectId` do snapshot depende do índice que montou o conjunto. O hash prova que o conjunto não mudou depois de congelado; não prova, sozinho, que ele foi recortado certo. Se um dia isso precisar ser reconferível a partir do próprio conteúdo, o caminho é registrar a origem no momento do congelamento — e não no registro reutilizável.
- **O mesmo identificador de comparável pode existir em dois casos** sem que um sobrescreva o outro. Ele é único dentro de `(organização, avaliação)`, não globalmente.
- **O isolamento por organização da #104 continua valendo** e ficou mais estreito de verificar: no teste daquela issue as duas organizações passaram a operar sob as mesmas coordenadas de caso e avaliando, de modo que o escopo por avaliação não possa mascarar um vazamento institucional.
- **A amostra segue em memória.** Esta decisão trata do recorte, não da persistência; quando a amostra descer para o banco, o recorte `(organização, avaliação, avaliando)` é o que a chave primária e o RLS precisam reproduzir.
- **A cópia da biblioteca para dentro de um caso continua vivendo no rascunho**, não na amostra auditada. Se um dia a amostra auditada ganhar uma rota de importação da biblioteca, ela nasce copiando com origem e hash congelados, e não referenciando o registro vivo.
