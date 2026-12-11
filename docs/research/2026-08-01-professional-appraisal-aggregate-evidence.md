# Pesquisa independente: agregado de avaliação profissional concluída

- Data: 2026-08-01
- Issue: #8
- Escopo: fontes primárias locais do AIMOB — `CONTEXT.md`, `docs/adr`, a especificação interna de autosave do rascunho (não publicada), `packages/contracts`, `apps/api`, `infra/database/migrations` e testes relevantes.
- Método: leitura de contratos, código, migrações e testes; as referências abaixo indicam linhas exatas ou intervalos aproximados do estado lido.

Este arquivo é uma nota de evidências, não um ADR e não altera o modelo do produto. O ADR #8 precisa interpretar os fatos abaixo; a existência de um arquivo de ADR #8 no working tree não foi usada como prova dos achados.

## Resultado executivo

1. O agregado persistido que organiza o trabalho é `AppraisalCase`, identificado principalmente por `organizationId + appraisalId`. Ele reúne finalidade, objetivo, dossiê, amostra, snapshots, execuções, resultados e versões de laudo, mas não é, por si só, uma unidade profissional concluída.
2. O dossiê possui `PropertyRecord`, `InspectionRecord`, `EvidenceRecord`, registros de mercado e auditoria. Todos os contratos e consultas observados são escopados ao caso; não há vínculo de avaliando nos registros de vistoria ou evidência.
3. O rascunho aceita de 1 a 100 `SubjectProperty`, com designações únicas, e a execução aceita projeções para vários avaliandos. Porém, `SubjectProperty` não possui identificador estável próprio, e o payload de projeção usa `designation` e `values`.
4. `ValuationResult` é imutável, versionado por caso e ligado a `modelRunId`; contém `adoptedValue`, justificativa e `decisionHash`. Não foi localizado um agregado/contrato separado chamado decisão profissional. A adoção do valor está semanticamente dentro do resultado atual.
5. `ReportVersion` é versionado e tem vínculos exatos com `appraisalId`, `valuationResultId`, `modelRunId`, job, hash, perfil, artefatos e submissão. A montagem atual, contudo, consulta o último snapshot, execução e resultado do caso e escolhe o último `PropertyRecord` e `InspectionRecord`; não resolve uma unidade por avaliando.
6. Assinatura profissional aparece como requisito manual de conformidade e como narrativa de profissional/registro. Não foi localizado, no escopo pesquisado, um contrato, tabela ou artefato persistido de assinatura com identidade, hash e evento próprios.
7. Submissão, revisão do laudo e aprovação institucional existem como `report_submissions`, `approvals` e estados de `ReportVersion`. Isso não equivale automaticamente à promessa de `professional_validation` do contrato normativo, nem a um registro separado de revisão profissional por avaliando.

## Achados factuais

### 1. Caso, dossiê e finalidade

O contrato `AppraisalCase` exige `id`, `organizationId`, título, finalidade, status, revisão, autoria e data; a finalidade é um enum com alienação, aquisição, garantia, locação, desapropriação e outro. A máquina de estados permite `draft → collecting → modeling → in_review → approved → archived`, com retornos limitados entre coleta/modelagem/revisão (`packages/contracts/src/index.ts:591-632`). A migração-base persiste a finalidade, objetivo, perfis normativos, autor, aprovação legada e revisão do caso (`infra/database/migrations/001_foundation.sql:35-51`).

O repositório de caso expõe criação, busca, transição de status e busca de snapshot apenas por `organizationId` e `appraisalId`; não há uma operação de conclusão profissional ou de carregamento de uma unidade target-scoped (`apps/api/src/appraisals/appraisal.repository.ts:6-42`).

O dossiê expõe propriedades, vistorias, evidências, mercado e auditoria. Todas as operações de propriedade, vistoria e evidência recebem `appraisalId`; nenhuma recebe um identificador de avaliando (`apps/api/src/dossier/dossier.repository.ts:3-24`). As consultas PostgreSQL também listam essas entidades por tenant e caso (`apps/api/src/dossier/postgres-dossier.repository.ts:18-31`).

O banco reforça os vínculos tenant/caso de propriedades, vistorias, evidências, mercado e auditoria (`infra/database/migrations/008_appraisal_dossier.sql:21-31,44-60,70-115`). A proteção de tenant é aplicada às tabelas do caso na migração de segurança institucional, incluindo `appraisal_cases`, `properties`, `inspections`, `evidence`, snapshots, execuções, resultados, laudos, aprovações e auditoria (`infra/database/migrations/017_institutional_security.sql:66-84`).

### 2. Avaliando e vistoria

Há duas representações relacionadas, mas não equivalentes, do avaliando:

- `PropertyRecord` é uma entidade persistida do dossiê, com `id`, `organizationId`, `appraisalId`, designação, tipologia, endereço, matrícula, atributos, revisão, autoria e datas (`packages/contracts/src/index.ts:30-48`).
- `SubjectProperty` é uma estrutura de entrada/projeção do rascunho e da execução, com designação, endereço, matrícula e valores numéricos; a coleção aceita de 1 a 100 itens e só exige designações únicas dentro do array (`packages/contracts/src/index.ts:385-413`).

O contrato de `SubjectProperty` não contém `id`, `propertyId` ou outra chave estável. A unicidade atual é textual e normalizada por designação (`packages/contracts/src/index.ts:397-411`). A spec de autosave confirma que `subjectProperties` é parte editável do documento do rascunho, junto com variáveis, comparáveis e configuração de modelo (especificação interna de autosave, não publicada).

`InspectionRecord` é ligado ao caso, tem `performed` ou `not_performed`, revisão, condições, limitações, justificativa e `inspectedBy`. O contrato exige justificativa de ao menos 20 caracteres para `not_performed` (`packages/contracts/src/index.ts:50-68`). A migração aplica a mesma regra no banco (`infra/database/migrations/008_appraisal_dossier.sql:33-60`). A identidade de `inspected_by` foi convertida de FK para texto limitado entre 1 e 200 caracteres (`infra/database/migrations/018_inspection_professional_identity.sql:1-6`); portanto, ela não é atualmente uma referência forte ao usuário ou a um registro profissional.

Os testes confirmam que uma vistoria sem justificativa é rejeitada, que `not_performed` pode ser atualizado para `performed` mediante revisão e justificativa da alteração, e que a revisão é monotônica no fluxo de dossiê (`apps/api/test/app.e2e.spec.ts:841-857,859-878`).

### 3. Evidências e proveniência do dossiê

`EvidenceRecord` é ligado ao caso e pode apontar opcionalmente para uma vistoria. Ele conserva nome original, object key, tipo de mídia, SHA-256, tamanho, captura, metadados, autoria e data (`packages/contracts/src/index.ts:70-85`). O banco exige vínculo tenant/caso e, quando informado, vínculo tenant/caso/vistoria; uma trigger torna a linha imutável (`infra/database/migrations/008_appraisal_dossier.sql:62-79,123-131`).

A evidência sem `inspectionId` é permitida pelo contrato e pela API. O código de conformidade trata como aplicável à vistoria tanto a evidência sem vistoria quanto a evidência apontando para a vistoria escolhida (`apps/api/src/reports/report-compliance.ts:162-173`). Isso cria uma distinção factual entre evidência compartilhada no caso e evidência vinculada a uma vistoria, mas não existe hoje um `subjectPropertyId` ou um escopo explícito de aplicabilidade por avaliando.

A auditoria conserva ator, ação, entidade, identificador, motivo e before/after no contrato (`packages/contracts/src/index.ts:114-127`). Os testes de dossiê confirmam auditoria de propriedade, vistoria, evidência e registros de mercado e isolamento por tenant (`apps/api/test/app.e2e.spec.ts:789-825,859-884`).

### 4. Rascunho, snapshot e execução

O rascunho é um agregado separado e editável. A spec exclui explicitamente resultados, diagnósticos, snapshots, aprovações e laudos do rascunho (especificação interna de autosave, não publicada). O documento contém variável dependente, definições de variáveis, `subjectProperties`, elementos de mercado e configuração do modelo (idem).

As validações do documento exigem que cada projeção tenha exatamente as variáveis independentes declaradas e que não existam IDs repetidos de comparáveis (`packages/contracts/src/index.ts:786-855`). O banco separa o documento corrente, elementos de mercado e ledger de revisões; hashes, revisão, request id e metadados do ledger são protegidos (`infra/database/migrations/019_appraisal_drafts.sql:1-63,65-99`).

Antes da busca ou cálculo, a referência confirmada do rascunho é usada para materializar o snapshot e criar a execução; snapshot e `model_run` preservam `draftRevision` e `draftHash`, e não há caminho público de escrita bruta para esses artefatos (especificação interna de autosave, não publicada). A migração adiciona as FKs compostas da revisão/hash do rascunho a snapshots e execuções (`infra/database/migrations/019_appraisal_drafts.sql:101-121`).

`ModelRunRecord` tem `appraisalId`, `datasetSnapshotId`, `draftRevision`, `draftHash`, job, estado, versão do motor, perfil, seed, input hash, parâmetros, resultado e result hash (`apps/api/src/model-runs/model-run.types.ts:71-94`). Seus parâmetros permitem uma projeção singular ou `subjectProperties` múltiplos (`apps/api/src/model-runs/model-run.types.ts:17-30`). O serviço valida cada propriedade contra as variáveis e serializa as projeções como `{ designation, values }`, sem carregar um ID estável de `PropertyRecord` (`apps/api/src/model-runs/model-run.service.ts:141-161,227-283`).

`dataset_snapshots` é ligado ao caso, tem hash e contagem de registros; commits de snapshot são append-only e não podem ser atualizados ou apagados (`infra/database/migrations/001_foundation.sql:118-129`; `infra/database/migrations/009_dataset_snapshot_commits.sql:5-34`). A migração de revisão também torna snapshots imutáveis (`infra/database/migrations/013_report_review_hardening.sql:1-9`).

### 5. Resultado automático e decisão de valor

`ValuationResultRecord` é identificado por caso, execução e revisão. Ele contém tipo de resultado, grandeza dependente, valor central, valor adotado, intervalos de confiança/predição/arbítrio/admissível, justificativa, perfil, versão do motor, hash do resultado do modelo, `decisionHash`, autor e data (`apps/api/src/valuation-results/valuation-result.types.ts:31-60`). A migração de resultados exige vínculo tenant/caso e tenant/execução, cria revisão única por caso e protege as linhas contra update/delete (`infra/database/migrations/005_immutable_valuation_results.sql:1-29`).

O serviço só aceita uma regressão concluída com `resultHash`, extrai a projeção persistida da execução, exige valor adotado e valida a interseção do valor adotado com o intervalo admissível. Uma adoção divergente da estimativa exige justificativa profissional com ao menos 20 caracteres (`apps/api/src/valuation-results/valuation-result.service.ts:219-284`). O registro é então criado com revisão monotônica e `decisionHash` calculado sobre a revisão completa (`apps/api/src/valuation-results/valuation-result.service.ts:303-353`).

Não foi localizado um tipo `ValuationDecision` ou tabela equivalente no escopo pesquisado. O fato persistido hoje é um resultado avaliatório que já carrega semântica de adoção (`adoptedValue`, `justification`, `decisionHash`), não uma decisão profissional independente. Os testes confirmam que revisões posteriores preservam a primeira adoção e que `latest` é resolvido pelo caso (`apps/api/test/valuation-result.service.spec.ts:205-221,418-436`).

Também não há `subjectPropertyId` no `ValuationResultRecord`, no DTO de criação ou no hash canônico da revisão (`apps/api/src/valuation-results/valuation-result.dto.ts:48-85`; `apps/api/src/valuation-results/valuation-result.service.ts:181-209`). A entrada pode fornecer área do imóvel, mas isso não é uma identidade de avaliando.

### 6. Laudo e montagem da linhagem atual

`ReportVersion` exige `appraisalId`, `valuationResultId`, `modelRunId`, job, revisão, tipo, hash de conteúdo, perfil, artefatos, contexto profissional, submissão opcional e aprovação opcional (`packages/contracts/src/index.ts:1381-1403`). O contexto contém solicitante, documentos usados, diagnóstico, justificativas metodológicas, pressupostos, limitações, profissional responsável, registro profissional e data-base (`packages/contracts/src/index.ts:1252-1265`).

As regras do ciclo de vida distinguem `generating`, `ready`, `in_review`, `approved`, `rejected`, `failed` e `superseded` (`packages/contracts/src/index.ts:1236-1248`). A migração exige que laudos não legados tenham resultado, execução e job vinculados, hashes de conteúdo e artefatos DOCX/PDF-A completos quando chegam a estados prontos ou de revisão (`infra/database/migrations/010_report_lifecycle.sql:37-102`). A trigger impede apagar laudos e impede alterar conteúdo/proveniência de artefatos prontos, em revisão, rejeitados ou superados; também restringe transições (`infra/database/migrations/010_report_lifecycle.sql:142-180`).

Na criação do laudo, o serviço carrega caso, propriedades, vistorias, último snapshot, última regressão e último resultado, todos por `appraisalId` (`apps/api/src/reports/report.service.ts:174-188`). Ele exige a presença de uma propriedade, vistoria, snapshot, amostra ativa, execução concluída e resultado compatível, conferindo snapshot, `modelRunId`, `resultHash` e perfil (`apps/api/src/reports/report.service.ts:189-212`). Em seguida, escolhe a propriedade e a vistoria de maior revisão e monta um único payload (`apps/api/src/reports/report.service.ts:214-295`).

O repositório PostgreSQL materializa o mesmo padrão: `ORDER BY ... LIMIT 1` para propriedade, vistoria, snapshot commit, execução concluída e resultado por caso (`apps/api/src/reports/postgres-report.repository.ts:122-159`). Portanto, o vínculo exato entre laudo e resultado/execução existe, mas o vínculo de propriedade/vistoria é resolvido por recência, não por uma unidade de avaliando previamente identificada.

O resultado da execução pode conter `projections` nomeadas, e o payload do laudo preserva `named_projections`; contudo, o vínculo canônico do `ReportVersion` continua sendo `valuationResultId + modelRunId`, sem `subjectPropertyId` (`apps/api/src/reports/report.service.ts:219-236,276-295`).

O hash de estado de revisão inclui um único `property`, uma única `inspection`, a lista de evidências, snapshot, execução, valuation e laudo (`apps/api/src/reports/report-compliance.ts:12-31,113-132`). A conformidade exige correspondência entre snapshot, execução, resultado e hashes; ausência de vistoria bloqueia, vistoria não realizada exige justificativa manual e vistoria realizada sem evidência também exige justificativa manual (`apps/api/src/reports/report-compliance.ts:152-173,193-225`).

Os testes confirmam: dossiê ou snapshot vazio bloqueia criação; vínculo de resultado/execução divergente bloqueia; verificações manuais precisam de justificativas exatamente correspondentes; ausência de objetivo ou vistoria bloqueia; `not_performed` e ausência de evidência não são convertidos em conformidade automática (`apps/api/test/report.service.spec.ts:176-273`).

### 7. Assinatura, responsabilidade, revisão e aprovação

O relatório de conformidade possui uma entrada manual `report.professional-signature`, referenciada pelo registro profissional narrado no contexto do laudo (`apps/api/src/reports/report-compliance.ts:214-220`). Isso comprova que o fluxo reconhece uma exigência de qualificação/assinatura externa, mas o contrato `ReportVersion` não contém `signatureId`, certificado, hash de assinatura, momento de assinatura ou evento de assinatura (`packages/contracts/src/index.ts:1364-1403`). A pesquisa nas migrações, contratos e módulos delimitados não localizou tabela ou repositório dedicado de assinatura; o limite factual é que hoje há uma exigência manual, não uma assinatura persistida verificável.

O contrato normativo separa `professional_validation`, `institutional_approval` e `conformity_claim`; promessa satisfeita exige evidência, validação profissional exige ator identificado e aprovação institucional exige validação profissional prévia (`packages/contracts/src/normative-governance.ts:18-40,137-151,170-238`). A função de estado também não trata validação profissional como aprovação institucional (`packages/contracts/src/normative-governance.ts:275-301`).

No ciclo de laudo, a submissão cria um snapshot de conformidade com hash, usuário e timestamp, ligado por FK ao relatório; a submissão é imutável (`infra/database/migrations/012_report_approval.sql:17-60,134-142`). A decisão de aprovação/rejeição contém `reviewerId`, hash do laudo, hash de conformidade, note/reason e timestamp; a decisão também é imutável (`packages/contracts/src/index.ts:1296-1326`; `infra/database/migrations/012_report_approval.sql:62-111,144-152`).

O serviço exige papel de reviewer/administrator para aprovar ou rejeitar, e só aceita relatório submetido em `in_review` (`apps/api/src/reports/report.service.ts:405-433`). O repositório revalida hash de conteúdo, hash de conformidade, resultado, execução e relatório mais recente; se houver drift, retorna o laudo a `ready` e o caso a `modeling`. Quando a organização exige segregação, bloqueia o usuário que criou o laudo, criou a valuation, criou o caso ou submeteu a revisão (`apps/api/src/reports/postgres-report.repository.ts:385-415`).

Esse mecanismo é uma revisão/decisão do laudo com aprovação institucional, não um registro independente de revisão profissional target-scoped. Os testes demonstram a exigência de papel, a decisão atômica, a rejeição com motivo, a verificação pública apenas para relatório aprovado e a criação de nova linhagem ao reabrir (`apps/api/test/report.service.spec.ts:275-316`; `apps/api/test/report-postgres.integration.spec.ts:390-452,544-560`).

### 8. Guard de “approved appraisal aggregate”

A migração `014_approved_appraisal_aggregate.sql` adiciona `aggregate_revision` a `appraisal_cases` e fornece uma função que bloqueia mutações quando o status do caso está `approved` ou `archived`; triggers propagam o guard para propriedades, vistorias, evidências, snapshots, execuções, resultados, conformidade, laudos e jobs (`infra/database/migrations/014_approved_appraisal_aggregate.sql:20-72,78-161`).

Esse guard é uma fronteira de mutabilidade do agregado de caso. Ele não cria uma entidade de conclusão profissional, não adiciona identidade de avaliando e não separa decisão, assinatura ou revisão profissional. O teste de concorrência confirma que uma aprovação terminal impede mutação concorrente de propriedade e criação de novo laudo, e que os artefatos aprovados permanecem imutáveis (`apps/api/test/report-postgres.integration.spec.ts:390-451,454-564`).

## Conflitos e limites encontrados

### Conflito 1 — múltiplos avaliandos versus artefatos singulares por caso

O rascunho e a execução aceitam vários avaliandos (`packages/contracts/src/index.ts:397-413,786-841`; `apps/api/src/model-runs/model-run.types.ts:17-30`). Já resultado e laudo são consultados e versionados principalmente por `appraisalId`, e a montagem do laudo escolhe uma propriedade/vistoria por recência (`apps/api/src/reports/report.service.ts:181-215`; `apps/api/src/reports/postgres-report.repository.ts:126-158`). A designação no array não basta para impedir que uma adoção ou laudo de um alvo seja atribuído a outro.

### Conflito 2 — decisão profissional misturada ao resultado automático

O resultado persistido já possui valor adotado, justificativa e hash de decisão (`apps/api/src/valuation-results/valuation-result.types.ts:41-58`), mas não há uma entidade separada de decisão profissional. Isso torna possível preservar a imutabilidade do número sem ainda representar, como agregado, autor, escopo, pressupostos, limitações e relação com revisão/assinatura.

### Conflito 3 — assinatura reconhecida, mas não persistida como prova

O fluxo exige uma justificativa manual para qualificação/assinatura externa (`apps/api/src/reports/report-compliance.ts:214-220`), enquanto o contexto apenas registra texto de profissional e registro (`packages/contracts/src/index.ts:1252-1265`). Não há evidência local de assinatura criptográfica, arquivo assinado, certificado, `ART/RRT` ou evento de assinatura integrado ao hash do laudo.

### Conflito 4 — aprovação de laudo versus validação profissional normativa

`ApprovalRecord` e `approvals` são decisões imutáveis de revisão do laudo por usuário com papel apropriado (`packages/contracts/src/index.ts:1306-1326`; `infra/database/migrations/012_report_approval.sql:90-111`). O vocabulário normativo, porém, exige uma promessa separada de validação profissional antes da aprovação institucional (`packages/contracts/src/normative-governance.ts:220-238`). A implementação atual não demonstra que esses dois fatos sejam o mesmo registro nem que ambos tenham escopo por avaliando.

### Limite 1 — identidade profissional inconsistente

O caso registra `createdBy`, a vistoria registra `inspectedBy` como texto, o laudo registra profissional e registro como narrativa e a aprovação registra `reviewerId`. Eles não formam uma chave profissional única nem um registro de credencial compartilhado (`infra/database/migrations/001_foundation.sql:35-50,67-75`; `infra/database/migrations/018_inspection_professional_identity.sql:1-6`; `packages/contracts/src/index.ts:1252-1265,1306-1326`).

### Limite 2 — evidência sem escopo de avaliando

Evidência pode ser do caso ou de uma vistoria, mas o contrato atual não informa a quais `SubjectProperty` ela se aplica. O algoritmo de conformidade considera evidência sem `inspectionId` junto da evidência da vistoria atual (`apps/api/src/reports/report-compliance.ts:162-173`). A distinção compartilhada/target-scoped ainda precisa ser decidida e expressa.

### Limite 3 — reabertura cria nova linhagem de caso, não uma conclusão por avaliando

Ao reabrir um caso aprovado, a implementação cria novo `appraisalId`, `parentAppraisalId` e `reopenedFromReportId`, preservando os artefatos anteriores e começando o novo caso em `draft` (`infra/database/migrations/012_report_approval.sql:6-15,57-60`; `apps/api/src/reports/postgres-report.repository.ts:465-522`; `apps/api/test/report-postgres.integration.spec.ts:544-560`). Isso fornece uma base de linhagem, mas não define como um caso com vários avaliandos será reaberto ou substituído parcialmente.

### Limite 4 — ausência de cenários de mistura nos testes observados

Os testes lidos verificam dossiê, hashes, estado de vistoria, revisão, aprovação concorrente e reabertura, mas os cenários observados usam um avaliando/propriedade por caso. Não foi localizado, no conjunto de testes consultado, um caso-ouro que prove dois avaliandos compartilhando uma execução e gerando dois resultados, decisões, laudos e revisões sem mistura. Essa ausência não prova defeito por si só; indica uma lacuna de cobertura para o ADR e para a futura implementação.

## Implicações para o ADR #8

Os achados sustentam que o ADR deve, no mínimo, responder às perguntas abaixo sem assumir que o esquema atual já as resolve:

1. **Unidade canônica:** separar `AppraisalCase`/dossiê, que são o contêiner do trabalho, da unidade profissional concluída. Se a unidade for por avaliando, exigir uma identidade estável própria e não usar designação, índice, primeiro item ou “última versão” como identidade.
2. **Chave de escopo:** definir a composição mínima que deve ser repetida e validada em cada artefato target-scoped: tenant, caso/linhagem, avaliando, finalidade, revisão de conclusão e manifesto/hashes.
3. **Avaliando persistido versus avaliando de modelagem:** decidir como `PropertyRecord` se relaciona com `SubjectProperty` do rascunho. A designação precisa deixar de ser a única ponte entre o dossiê e as projeções.
4. **Compartilhamento explícito:** permitir que snapshot e `ModelRun` sirvam a vários avaliandos, mas exigir que cada projeção/resultado, adoção, laudo, assinatura e revisão carregue o avaliando correspondente. Evidência compartilhada deve declarar seu escopo; evidência específica deve apontar o alvo.
5. **Decisão profissional:** separar semanticamente a adoção profissional do resultado estatístico, mesmo que uma migração futura mantenha compatibilidade com `adoptedValue`/`decisionHash`. O contrato deve incluir bases escolhidas, justificativa, pressupostos, limitações e responsável.
6. **Manifesto do laudo:** substituir joins implícitos de “último caso” por referências exatas ao snapshot, execução, resultado por avaliando, decisão, evidência, perfil e versão do laudo. Divergência de tenant, caso, alvo, revisão ou hash deve bloquear a conclusão.
7. **Assinatura e responsabilidade:** decidir se assinatura é fato persistido próprio, com versão do laudo, hash/manifesto, signatário, registro, instante e ART/RRT quando aplicável. O requisito manual atual não prova esse vínculo.
8. **Revisão profissional versus aprovação institucional:** manter separados o veredicto profissional independente, a aprovação organizacional do pacote/laudo e eventual claim normativo, conforme a taxonomia já definida (`docs/adr/0001-normative-claim-taxonomy-and-profile-governance.md:15-27`; `packages/contracts/src/normative-governance.ts:220-238`).
9. **Conclusão e reabertura:** definir os fatos necessários para chamar uma unidade de concluída e garantir que correção material após assinatura/revisão crie nova revisão/linhagem, preservando os artefatos históricos. `approved` do caso e `approved` do laudo não devem ser usados como sinônimo automático de “profissionalmente concluída”.
10. **Casos-ouro:** incluir no protocolo de decisão pelo menos: dois avaliandos com um `ModelRun` compartilhado; evidência compartilhada e específica; resultado/decisão de um alvo incompatível com outro; vistoria `not_performed`; hash divergente; autor igual ao revisor; e reabertura após laudo assinado/aprovado.

## O que a pesquisa não prova

- Não prova conformidade normativa do AIMOB, suficiência de um laudo, validade estatística de um método ou autorização de claim.
- Não prova a existência de uma assinatura digital ou de integração de ART/RRT; os fontes lidos apenas identificam profissional/registro e exigem uma verificação manual de assinatura.
- Não prova que `ApprovalRecord` seja a validação profissional independente exigida pela governança; os contratos locais tratam aprovação e validação como conceitos distintos.
- Não define uma migração, API, tabela, estado ou implementação. Essas decisões pertencem ao ADR e às costuras de implementação posteriores.

## Fontes primárias consultadas

- `CONTEXT.md:3-24` — vocabulário de promessas normativas, evidência vinculada e paridade.
- `docs/adr/0001-normative-claim-taxonomy-and-profile-governance.md:13-36` — ordem entre conteúdo derivado, validação profissional, aprovação institucional e claim.
- Especificação interna de autosave do rascunho (não publicada) — fronteira do rascunho, hashes, snapshots, execuções, auditoria e revisão.
- `packages/contracts/src/index.ts:30-137,385-413,591-632,768-859,1236-1403` — contratos de dossiê, avaliando, caso, rascunho e laudo.
- `packages/contracts/src/normative-governance.ts:18-70,137-238,275-301` — promessas normativas, evidência e dependências entre validação/aprovação/claim.
- `apps/api/src/dossier/dossier.repository.ts:3-24` — fronteira atual do dossiê por tenant/caso.
- `apps/api/src/model-runs/model-run.types.ts:17-30,71-111` e `apps/api/src/model-runs/model-run.service.ts:141-161,227-293` — projeções múltiplas, snapshot e execução.
- `apps/api/src/valuation-results/valuation-result.types.ts:31-60` e `apps/api/src/valuation-results/valuation-result.service.ts:219-353` — resultado, adoção, justificativa, hashes e revisões.
- `apps/api/src/reports/report.service.ts:174-296,329-447`, `apps/api/src/reports/report-compliance.ts:12-31,152-225` e `apps/api/src/reports/postgres-report.repository.ts:122-184,385-522` — montagem do laudo, conformidade, drift, segregação e reabertura.
- `infra/database/migrations/001_foundation.sql:35-250`, `005_immutable_valuation_results.sql:1-29`, `008_appraisal_dossier.sql:21-131`, `009_dataset_snapshot_commits.sql:5-34`, `010_report_lifecycle.sql:26-180`, `012_report_approval.sql:6-165`, `013_report_review_hardening.sql:1-74`, `014_approved_appraisal_aggregate.sql:20-220`, `018_inspection_professional_identity.sql:1-6` e `019_appraisal_drafts.sql:1-146` — persistência, FKs, hashes, imutabilidade e guards.
- `apps/api/test/report.service.spec.ts:176-318`, `apps/api/test/app.e2e.spec.ts:565-603,789-884`, `apps/api/test/report-postgres.integration.spec.ts:390-564`, `apps/api/test/valuation-result.service.spec.ts:205-236,418-436` e `packages/contracts/test/report-contracts.spec.ts:36-113` — comportamento testado e limites de cobertura observados.
