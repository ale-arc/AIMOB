# ADR 0003: agregado canônico de avaliação profissional concluída

- Status: Accepted
- Data: 2026-08-01
- Escopo: AIMOB Urbano, avaliação profissional por avaliando

## Contexto

O AIMOB já possui um caso de avaliação (`AppraisalCase`) que organiza finalidade, objetivo, rascunho, dossiê, amostra, execuções, resultados e versões de laudo. A implementação também possui uma proteção de imutabilidade chamada “approved appraisal aggregate”. Essa proteção é uma fronteira de mutação do caso e não resolve, sozinha, qual é a unidade profissional que pode ser concluída, assinada e revisada.

O caso pode conter vários avaliandos. O contrato atual de `SubjectProperty[]` exige designações únicas, mas não oferece ainda uma identidade estável própria para cada avaliando. Os contratos e as tabelas de execução e laudo também ainda usam principalmente `appraisalId`. Se consumidores puderem escolher um avaliando pela posição do array, pelo primeiro resultado ou pela versão mais recente, um único caso poderá produzir uma decisão, um laudo ou uma revisão pertencente a outro avaliando.

A questão da issue [#8](https://github.com/ale-arc/aimob-privado/issues/8) exige uma unidade canônica que una responsabilidade profissional e rastreabilidade sem transformar o resultado automático, o laudo, a assinatura ou a aprovação institucional em sinônimos.

## Decisão

### 1. Unidade canônica

A unidade canônica é o **agregado de avaliação profissional concluída**, chamado `ProfessionalAppraisal` no vocabulário técnico. Ele representa **um único avaliando**, dentro de um caso e de uma revisão de conclusão, para uma finalidade e um escopo metodológico definidos.

Sua identidade lógica é o valor `ConclusionScope`, que combina:

```text
organização + caso de avaliação + avaliando estável + revisão da conclusão
```

O `ConclusionScope` também carrega, no manifesto congelado, a finalidade, o método, a identidade completa do perfil normativo, a tipologia, o cenário, o ambiente e as tolerâncias. A finalidade não é uma segunda chave porque o caso possui uma finalidade única; mudar a finalidade cria nova linhagem. O conjunto de métodos/perfis faz parte do manifesto; alterar qualquer elemento material cria nova revisão. O identificador do avaliando é obrigatório na unidade profissional e em todo artefato que tenha resultado específico. Designação, endereço, posição no array, ordem de importação, `modelRunId` isolado ou “última versão” não substituem essa identidade.

`AppraisalCase` continua sendo o agregado de caso e a fronteira transacional existente para mutações do dossiê e seu ciclo de vida. `ProfessionalAppraisal` é um segundo agregado raiz, de conclusão: possui o `ConclusionScope`, a `ValuationDecision`, a linhagem, o estado de conclusão e o manifesto de fechamento. O resultado do motor, o snapshot, o laudo, a assinatura e a revisão são fatos/artefatos imutáveis externos referenciados por identificadores e hashes; não são filhos que o agregado possa editar. A coordenação do fechamento é um serviço de domínio/aplicação de leitura cruzada: verifica a referência exata entre os limites e grava somente o estado/manifesto do agregado de conclusão. Ela não transforma o caso inteiro em um agregado gigante, não abre uma transação distribuída de mutação e não permite mutação cruzada implícita. Um caso pode conter zero, um ou vários agregados de conclusão profissional. Portanto:

- um caso aberto não é uma avaliação concluída;
- um caso com dois avaliandos produz duas unidades profissionais, mesmo que compartilhe amostra ou execução;
- uma decisão, um laudo, uma assinatura e uma revisão nunca representam automaticamente todos os avaliandos do caso;
- esta decisão define uma fronteira de domínio; ela não cria, por si só, uma tabela ou uma migração.

### 2. Relação entre os objetos

```mermaid
flowchart LR
  C["Caso / AppraisalCase"] --> S["Escopo: finalidade e objetivo"]
  C --> T["Avaliando / SubjectProperty"]
  C --> I["Vistoria"]
  C --> E["Evidências"]
  C --> D["Rascunho / AppraisalDraft"]
  D --> DS["Snapshot da amostra"]
  DS --> R["Execução / ModelRun"]
  R --> VR["Resultado por avaliando"]
  T --> PA["Avaliação profissional concluída"]
  S --> PA
  I --> PA
  E --> PA
  DS --> PA
  R --> PA
  VR --> PA
  PA --> VD["Decisão profissional"]
  PA --> RV["Laudo / ReportVersion"]
  RV --> SG["Assinatura e responsabilidade"]
  PA --> PR["Revisão profissional"]
  RV --> PR
  PA --> AP["Aprovação institucional separada"]
```

O agregado de conclusão coordena referências e invariantes. Ele não precisa carregar todos os bytes dos artefatos nem transformar snapshots, execuções e laudos imutáveis em filhos mutáveis de um objeto gigante.

| Objeto | Escopo canônico | Regra de relação |
| --- | --- | --- |
| Caso e dossiê | Caso, organização, finalidade e objetivo | Podem conter vários avaliandos e evidências compartilhadas. A finalidade é uma declaração do caso e é congelada na conclusão. |
| Avaliando | Um alvo de valor dentro do caso | Tem identidade estável. Qualquer projeção, decisão ou laudo específico deve carregá-la explicitamente. |
| Vistoria | Caso com conjunto fechado de avaliandos ou avaliando(s) explicitamente aplicável(is) | Registra `performed` ou `not_performed` e uma `InspectionApplicability`: `case_target_set` congela o hash do conjunto de avaliandos da conclusão; `subject_property_set` enumera os IDs. Vistorias distintas têm vínculo target-scoped. Adicionar um avaliando depois não o inclui retroativamente. O segundo estado exige justificativa e limitação; nunca é convertido implicitamente em vistoria realizada. |
| Evidência | Caso inteiro ou avaliando | É imutável, possui origem, hash, autoria, estado, histórico, justificativa e escopo de aplicação. Evidência compartilhada declara sua aplicabilidade; o nome do arquivo não a vincula. |
| Rascunho | Caso editável | Representa intenção e configuração antes da execução. Não é resultado, decisão, laudo ou conclusão. |
| Snapshot da amostra | Caso e revisão confirmada do rascunho | Congela dados, configuração e proveniência usados por uma execução. Não é a decisão profissional. |
| Execução/modelo | Método, perfil, parâmetros, ambiente e entrada congelada | Pode servir a mais de um avaliando. Seu resultado deve produzir projeções identificadas por avaliando, e não uma lista sem identidade. |
| Resultado | Execução e um avaliando | É a saída do motor, com diagnósticos e métricas. Não equivale à adoção profissional do valor. |
| Decisão profissional | Um avaliando e uma revisão de conclusão | Adota ou rejeita bases e valor(es) com justificativa, pressupostos, limitações e responsável identificado. Pode referenciar vários candidatos ou métodos. |
| Laudo | Uma unidade profissional e uma revisão de artefato | É uma versão imutável montada a partir do manifesto exato da decisão, resultados, evidências e perfil. Não consulta o “último” registro de cada tabela. |
| Assinatura | Uma versão específica do laudo e seu manifesto | Prova autoria e responsabilidade sobre hashes, identidade, data e escopo. O autor, o responsável técnico e o signatário têm papéis registrados e podem ser a mesma pessoa quando permitido; isso não os torna revisão nem aprovação. ART/RRT é vinculada e verificada quando aplicável ao escopo profissional. |
| Revisão profissional | Uma unidade profissional, decisão e hashes específicos | É sempre um veredicto independente e delimitado. O revisor deve ser diferente do autor e do responsável técnico daquela conclusão; políticas institucionais podem impor controles adicionais, nunca remover essa independência. Não edita evidências, decisão ou laudo históricos. |
| Aprovação institucional | Pacote, laudo e release da organização | Aceita ou rejeita o pacote de governança. É separada da conclusão profissional e não cria automaticamente claim de conformidade. |

### 2.1 Manifesto canônico

O fechamento usa um `ConclusionManifest` versionado. Na versão 1, ele contém os campos canônicos abaixo; referências carregam identificador e hash, não uma leitura implícita de “último” registro:

```text
schemaVersion
scope: organizationId, appraisalCaseId, caseLineageId, subjectPropertyId,
       conclusionRevision, purpose, methodProfileScope, typology, scenario,
       baseDate, environment, tolerancePolicy, targetSetHash,
       assuranceBinding, requirementPolicy
inspection: inspectionId, inspectionRevision, applicability, targetSetHash,
            state, justification, limitation, inspectionHash
evidence: evidenceId, role, applicability, state, source, justification, sha256
calculation: snapshotId/hash, modelRunId/inputHash, projectionKey,
             valuationResultId/revision/resultHash
decision: decisionId/revision/decisionHash, adoptedValue, basis, justification,
          assumptions, limitations
report: reportVersionId/revision/contentHash
responsibility: author, responsibleProfessional, signer, registrations
```

O manifesto exige uma representação canônica versionada e um hash de conteúdo; a política atual do repositório usa JSON UTF-8 canônico e SHA-256. Ele não inclui o corpo dos artefatos, e a escolha de schema de persistência, biblioteca de serialização, certificado ou provedor de assinatura fica para a implementação. A assinatura e a revisão são eventos posteriores que vinculam seus próprios identificadores, hashes, estado e data ao `manifestHash` e ao hash do laudo; ficam fora do conteúdo assinado para não criar ciclo. O registro final conserva também os hashes desses eventos.

`case_target_set` e `subject_property_set` não são rótulos livres: o primeiro significa o conjunto fechado de avaliandos capturado pelo `targetSetHash` na revisão; o segundo significa a lista explícita de `subjectPropertyId` gravada no manifesto. Uma vistoria pode ter várias referências no caso, mas cada conclusão seleciona as referências aplicáveis por ID e revisão, nunca por recência.

### 2.2 Papéis profissionais e assurance

`ProfessionalIdentity` é o conceito canônico para um ator profissional: identidade estável, tipo/número de registro, jurisdição, papel, evidência da credencial e data de verificação. O autor pode ser o responsável técnico e o signatário quando o escopo permitir, mas os papéis permanecem registrados separadamente. O revisor sempre é outra identidade profissional, com sua própria evidência e decisão.

`requirementPolicy` resolve, por escopo, `requiresSignature`, `requiresArtRrt` e `requiresProfessionalValidation`. `requiresSignature` é verdadeiro para toda unidade `completed`; `requiresArtRrt` e `requiresProfessionalValidation` só podem ser falsos quando a política do escopo registrar explicitamente essa decisão. Ausência ou ambiguidade da política bloqueia a conclusão, e não é tratada como “não aplicável”.

O evento de assinatura vincula `signatureId`, signatário, versão do laudo, `reportContentHash`, `manifestHash`, instante, mecanismo/credencial de assinatura e referência de ART/RRT quando aplicável. O evento de revisão vincula revisor, `manifestHash`, hash do laudo, hash da decisão, veredicto, justificativa e instante. Ausência de um desses vínculos impede a conclusão no escopo em que o fato for requerido.

`professionalReview` é o fato profissional da unidade. `professional_validation` é a promessa de assurance da [ADR 0001](0001-normative-claim-taxonomy-and-profile-governance.md), com estado `pending`, `satisfied`, `rejected` ou `withdrawn` e evidências próprias. `assuranceBinding` é explícito no `ConclusionScope`: `unbound` significa que a unidade não pode gerar claim normativo; uma referência de assurance significa que o escopo é `assurance-bound` e exige `professional_validation` satisfeito antes do release. A revisão da unidade pode ser uma evidência dessa promessa, mas nunca a satisfaz por inferência: o registro de governança precisa declarar `satisfied` explicitamente.

### 3. Condição de conclusão

`ProfessionalAppraisal` só pode ser exposto como `completed` quando todos os fatos abaixo estiverem satisfeitos para o mesmo caso, avaliando e manifesto de revisão:

1. **Escopo fechado:** organização, caso, finalidade, objetivo, tipologia, método/perfil, data-base, limites, `assuranceBinding` e `requirementPolicy` estão identificados e não há referência cruzada. A política resolve explicitamente se ART/RRT é requerida; estado desconhecido bloqueia.
2. **Avaliando identificado:** o resultado pertence a um único `subjectPropertyId` estável; o endereço ou a designação servem para apresentação, não para resolver identidade.
3. **Vistoria representada:** o dossiê registra o estado real e uma `InspectionApplicability` fechada como `case_target_set` ou `subject_property_set`. O hash do conjunto de avaliandos está no manifesto; adicionar ou remover um avaliando, ou trocar a vistoria escolhida entre várias, cria nova revisão. Se não realizada, há justificativa, limitação e aceitação profissional explícita quando a política resolvida permitir seguir.
4. **Evidência suficiente:** fontes, documentos, amostra, exclusões, inspeção e limitações relevantes têm referências tipadas, hashes, autoria, estado, histórico e justificativas preservados; a identidade completa do perfil aplicável é parte do manifesto.
5. **Cálculo reproduzível:** o snapshot, a execução, o perfil, os parâmetros e os resultados exatos estão ligados ao avaliando. Falha, ausência ou `skipped` de uma checagem obrigatória bloqueia o escopo conforme a política de falha fechada da [ADR 0004](0004-method-homologability-evidence.md).
6. **Decisão adotada:** o profissional registra valor adotado, base de cálculo, método ou combinação de métodos, critérios de escolha, pressupostos, limitações e justificativa; o resultado automático continua sendo evidência, não decisão.
7. **Laudo versionado:** a versão contém o vínculo exato com decisão, resultado, execução, snapshot, evidências e perfil, além de hash de conteúdo e artefatos requeridos.
8. **Responsabilidade registrada:** autor, responsável técnico, signatário, registro profissional e o evento de assinatura estão vinculados à versão do laudo; ART/RRT é referenciada e verificada quando `requirementPolicy` a resolver como aplicável.
9. **Revisão satisfeita:** a revisão profissional independente cobre a mesma unidade, decisão, versão e hashes, e o revisor é distinto do autor e do responsável técnico. Segregação institucional pode acrescentar restrições, mas não torna a independência opcional.

A aprovação institucional e a autorização de um claim de conformidade não fazem parte da condição mínima de conclusão profissional. Elas seguem as promessas e estados da [ADR 0001](0001-normative-claim-taxonomy-and-profile-governance.md). Quando `assuranceBinding` for uma referência, `professional_validation` (campo `professionalValidation` nos contratos TypeScript) deve ser satisfeito explicitamente com evidência tipada da revisão/validação correspondente; `completed` não altera esse estado por inferência. Sem essa promessa satisfeita, a unidade pode estar concluída para uso profissional interno, mas não pode ser liberada como validação vigente ou claim de conformidade. Uma avaliação pode estar profissionalmente concluída e ainda ter `institutionalApproval` ou `conformityClaim` pendentes.

### 4. Invariantes contra mistura

O contrato entre os módulos deve preservar as seguintes invariantes:

- toda relação deve validar `organizationId` e `appraisalId` do mesmo caso;
- toda relação target-scoped deve validar também o identificador estável do avaliando;
- um artefato compartilhado deve declarar escopo de caso ou lista fechada de avaliandos aplicáveis; `InspectionApplicability` nunca significa “todos os avaliandos futuros” e vistoria sem alvo resolvido não pode fechar uma conclusão multiavaliando;
- um snapshot ou `ModelRun` compartilhado pode alimentar vários avaliandos, mas cada `ValuationResult`, decisão, laudo, assinatura e revisão deve carregar o alvo correspondente;
- uma decisão de um avaliando não pode satisfazer a decisão de outro avaliando do mesmo caso;
- referências entre casos são proibidas por padrão. Reuso autorizado deve gerar uma nova referência/snapshot no caso consumidor, com origem e hash preservados;
- a montagem do laudo deve resolver uma única unidade profissional e seu manifesto fechado, nunca fazer joins de “último resultado”, “último laudo” ou primeiro item de uma coleção;
- divergência de tenant, caso, avaliando, revisão, perfil, método ou hash bloqueia a conclusão e é registrada na auditoria;
- uma mudança material em finalidade, avaliando, amostra, modelo, método, perfil, decisão, laudo, assinatura ou revisão cria nova revisão de conclusão. A unidade concluída e seus artefatos anteriores permanecem imutáveis e podem ser marcados como históricos/superseded;
- toda nova revisão registra a relação canônica append-only `ProfessionalAppraisalSupersession { predecessorId, successorId, predecessorManifestHash, successorManifestHash, reason, actorId, occurredAt }`. Cada predecessor pode ter no máximo um sucessor vigente para o mesmo `ConclusionScope`; não há ciclos, a relação é única e o par é recíproco no estado materializado. `parentAppraisalId`/`reopenedFromReportId` complementam essa linhagem no caso, mas não a substituem;
- reabertura parcial cria nova conclusão somente para o avaliando afetado. Se um snapshot, método ou modelo compartilhado mudar materialmente, cada conclusão atingida recebe nova revisão e sua própria relação de supersessão; conclusões não atingidas permanecem históricas válidas.

### 5. Casos concretos

| Cenário | Comportamento canônico |
| --- | --- |
| Um caso contém dois avaliandos e um `ModelRun` comum | Cria duas conclusões profissionais. Cada resultado/projeção, decisão, laudo, assinatura e revisão aponta para seu avaliando; somente o snapshot ou a execução podem ser compartilhados. |
| O mesmo imóvel é avaliado para aquisição e garantia | São escopos de finalidade distintos. Abre-se novo caso ou nova linhagem de conclusão explicitamente relacionada; não se reaproveita uma conclusão como se fosse a outra. |
| Uma avaliação assinada precisa ser corrigida | Cria-se nova revisão/unidade de conclusão, preservando o laudo e a assinatura anteriores. O mecanismo de reabertura existente (`parentAppraisalId`/`reopenedFromReportId`) deve registrar a linhagem. |
| A vistoria não ocorreu | Mantém-se `not_performed`, a justificativa e as limitações. A conclusão só segue se o profissional aceitar formalmente a limitação no escopo aplicável; nunca se grava `performed` para liberar o fluxo. |
| Um documento serve para todos os avaliandos | Registra-se a evidência no escopo do caso com aplicabilidade compartilhada. Se o documento só sustenta um avaliando, a relação é target-scoped. |
| O autor também é o revisor | A revisão é sempre bloqueada; o revisor deve ser independente do autor e do responsável técnico. A aprovação institucional pode ter outro escopo e outro responsável, mas não corrige essa falha profissional. |

### 6. Compatibilidade com decisões existentes

- A migração `014_approved_appraisal_aggregate.sql` continua válida como guard de mutabilidade do agregado de caso. O termo “agregado aprovado” nessa migração não redefine a unidade profissional por avaliando.
- Os estados de `AppraisalCase` (`draft`, `collecting`, `modeling`, `in_review`, `approved`, `archived`) continuam governando o caso. Os estados de `ReportVersion` continuam governando o artefato. `completed` é uma conclusão profissional derivada do conjunto de fatos acima, não um alias automático de `approved`.
- `ApprovalRecord`, `report_submissions` e a função de verificação pública representam aprovação/entrega institucional e devem continuar separados de revisão profissional, assinatura e decisão de valor.
- O `ValuationResult` atual já carrega `adoptedValue`, justificativa e `decisionHash`; esses campos são a base persistida existente, mas não substituem semanticamente o agregado de decisão profissional definido aqui.
- O contrato atual de laudo liga `appraisalId`, `valuationResultId` e `modelRunId`, mas ainda não declara o avaliando no vínculo. Até que essa lacuna seja resolvida, nenhum consumidor pode declarar conclusão target-scoped a partir desse contrato sem uma referência adicional validada.

## Consequências

### Benefícios

- Um caso pode compartilhar dados e execução sem compartilhar indevidamente a decisão profissional.
- O resultado estatístico, a adoção de valor, o laudo, a assinatura, a revisão e a aprovação passam a ter responsabilidades distintas e auditáveis.
- A regra de “um avaliando por conclusão” torna verificável a identidade no relatório, na revisão e na responsabilidade profissional.
- A linhagem de reabertura e a imutabilidade existente podem ser reutilizadas sem editar um laudo assinado.

### Custos e trabalho posterior

- O contrato de avaliando precisa ganhar identidade estável e os contratos target-scoped precisam carregá-la; a designação única atual não é suficiente.
- Resultados, decisões, laudos, assinaturas e revisões precisarão validar a mesma chave composta de organização, caso, avaliando e revisão.
- Será necessário separar semanticamente a revisão profissional da aprovação institucional nos contratos que hoje usam `reviewerId`/`approval` para mais de uma finalidade.
- A integração concreta de assinatura, registro profissional e ART/RRT ainda exige contratos, verificação de identidade e validação independente; esta ADR define a relação e o gate, não implementa um provedor.
- Esta issue é uma decisão de wayfinding. Não altera tabelas, APIs ou claims de homologação; as próximas implementações devem seguir TDD nas costuras aprovadas e adicionar casos de dois avaliandos, reabertura, hash divergente e vistoria não realizada.

## Evidências e limites

- `packages/contracts/src/index.ts:385-413` define `SubjectProperty` e limita a coleção a designações únicas, mas ainda não fornece um identificador estável do avaliando.
- `packages/contracts/src/index.ts:591-632` define o ciclo de vida do caso, e `:1236-1403` define estados, contexto profissional, submissão, aprovação e vínculos atuais do laudo.
- `infra/database/migrations/008_appraisal_dossier.sql:4-79` vincula imóvel, vistoria e evidência ao caso e torna evidência imutável em `:123-131`.
- `infra/database/migrations/010_report_lifecycle.sql:37-102` exige referências de execução para laudos não legados; `:142-180` protege artefatos e transições do laudo.
- `infra/database/migrations/012_report_approval.sql:17-60,62-111,134-165` separa submissão, aprovação, hashes e linhagem de reabertura, com decisões de aprovação imutáveis.
- `infra/database/migrations/014_approved_appraisal_aggregate.sql:20-72,78-161` protege a mutabilidade do agregado `appraisal_cases` e propaga o guard para os registros do caso.
- A especificação interna de autosave do rascunho (não publicada) separa rascunho editável de snapshot/execução imutáveis, exige revisão/hash confirmados e preserva auditoria e segregação de revisor.
- `docs/REPORT_REFERENCE_ANALYSIS.md:3-43` separa cálculo, visualização e julgamento profissional e exige rastreabilidade da entrada ao resultado sem recálculo independente na interface.
- `docs/research/2026-08-01-professional-appraisal-aggregate-evidence.md:1-106` registra a inspeção independente dos contratos, serviços, migrações e testes e confirma a ausência atual de identidade target-scoped em vistoria, resultado, laudo e assinatura persistida.
- `docs/adr/0001-normative-claim-taxonomy-and-profile-governance.md` separa validação profissional, aprovação institucional e claim de conformidade.

Essas evidências sustentam a fronteira de domínio e os invariantes. Elas não provam, por si só, a conformidade normativa do AIMOB, a validade estatística de qualquer método ou a suficiência de um laudo sem validação profissional independente.
