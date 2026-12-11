# ADR 0005: módulos profundos e seams da arquitetura-alvo

- Status: Accepted (emendada — ver [Emendas](#emendas))
- Data: 2026-08-01
- Escopo: AIMOB Urbano, fundação comum às ondas P0-O5

## Contexto

As ADRs anteriores fixaram a taxonomia de promessas normativas, as ondas funcionais, a unidade profissional concluída e o critério de homologabilidade por método e cenário. Faltava decidir onde essas responsabilidades vivem e por quais interfaces elas se relacionam sem transformar o sistema em um agregado único ou espalhar semântica de método pelos consumidores.

O AIMOB atual já comprova uma separação operacional útil: NestJS coordena fluxo, autorização e persistência; Python executa estatística e geração documental; PostgreSQL conserva o estado e a fila durável. Porém, a composição NestJS ainda segue principalmente mecanismos técnicos. Dossiê, rascunho, execução, busca de modelos, resultado e laudo expõem repositórios próprios, enquanto o fluxo de laudo consulta vários deles para remontar o estado aplicável. O contrato compartilhado também concentra muitos conceitos heterogêneos, e o transporte entre runtimes ainda admite payloads genéricos.

Essa forma foi suficiente para a vertical linear inicial, mas não oferece localidade para P0-O5. Métodos de regressão, fatores, custo, renda, DEA ou redes neurais possuem entradas, falhas, diagnósticos, proveniência e evidências diferentes. Um módulo transversal para cada etapa técnica acumularia condicionais por método; um serviço de laudo que seleciona registros recentes continuaria vulnerável à mistura entre avaliandos; e a resolução independente de regras normativas em TypeScript e Python permitiria divergência silenciosa.

## Decisão

### 1. Topologia

O AIMOB evoluirá como **monólito modular por domínio em NestJS**, preservando Python como runtime especializado atrás de dois seams remotos versionados: execução de método e renderização documental.

- NestJS possui os fluxos de aplicação, autorização, invariantes de domínio, coordenação transacional e persistência.
- PostgreSQL/PostGIS permanece como sistema de registro e fila/outbox durável.
- Python possui as implementações numéricas dos métodos e a implementação de renderização, sem decidir workflow, adoção profissional, aprovação, release ou claim.
- Não haverá microserviço por método nem consistência eventual para decisões que exigem verificação imediata.
- Um módulo só será extraído para um workspace package quando existir um segundo consumidor real no mesmo runtime.

### 2. Módulos profundos e ownership

| Módulo | Possui | Interface externa pretendida |
| --- | --- | --- |
| `AppraisalCase` | Caso, finalidade, avaliandos estáveis, vistoria, evidência documental, rascunho e revisões | Aplicar comandos do caso e resolver uma referência confirmada sem expor repositórios internos |
| `MarketLibrary` | Comparáveis reutilizáveis e auditados no escopo da organização | Registrar/revisar observações e congelar uma cópia identificada por origem e hash no caso consumidor |
| `NormativePolicy` | Fontes, identidades, versões, linhagem, perfis oficiais/personalizados e snapshots normativos | Resolver e verificar um snapshot imutável; não homologar método nem decidir claim |
| `MethodExecution` | Snapshot de entrada, envelope, job/outbox, hashes, estados e índice de resultados | Iniciar uma execução a partir de referências confirmadas e consultar seu estado/resultado sem revelar fila ou persistência |
| `Methods/<method>` | Compilação específica, cálculo, busca/seleção quando aplicável, proveniência, diagnósticos, enquadramento candidato e evidência numérica | Compilar uma entrada canônica e validar/interpretar o envelope de resultado daquele contrato de método |
| `ProfessionalIdentity` | Identidades profissionais, registros, jurisdições, qualificações e fatos imutáveis de verificação | Verificar uma credencial profissional junto ao conselho competente por ports externos e devolver referência de evidência verificável; reconhecer, para outro módulo, a identidade que ele nomeia — como veredito, nunca como lista a filtrar; e anunciar que uma credencial foi verificada, sem interpretar o que isso significa para quem escuta |
| `Provisioning` | Credencial de acesso no provedor de identidade, usuário, vínculo de membro e papel na organização, e o nascimento da própria organização (bootstrap operacional) | Provisionar, convidar, desabilitar e reabilitar o acesso de uma pessoa, resolver a situação observável da sua credencial, e inaugurar uma organização com seu primeiro `administrator` convidado |
| `ProfessionalAppraisal` | `ConclusionScope`, `ValuationDecision`, `ConclusionManifest`, assinatura, vínculo de ART/RRT ao manifesto, revisão profissional, estado de conclusão, supersessão, o pacote documental publicado e a memória do que já foi relatado sobre a sustentação dele | Preparar, concluir e registrar a supersessão de uma unidade para um avaliando a partir de referências e hashes exatos; publicar o pacote documental e responder que pacotes a organização publicou, sob que responsabilidade técnica saíram e se ela ainda os sustenta |
| `Report` | `ReportAssembly`, versões e artefatos de laudo | Gerar, consultar e verificar uma projeção de uma conclusão preparada; não escolher fatos nem aprovar conclusão |
| `MethodAssurance` | `MethodAssuranceContract`, `AssuranceProfile`, matriz de evidências, homologabilidade, aprovação, release, claim e análise de impacto | Avaliar um perfil e registrar decisões de governança append-only sem executar método ou editar evidências produtoras |

`ArtifactStore`, relógio, geração de identificadores, banco e outbox são ports/adapters de infraestrutura. Eles não são módulos de domínio e não interpretam evidência, promessa ou conclusão.

Um módulo pode publicar mais de uma superfície, e `ProfessionalIdentity` publica duas: o serviço, que executa a verificação junto ao conselho, e um port de leitura escopado por organização, que outro módulo injeta. As duas são interface publicada. O que separa uma porta legítima de um acesso cruzado não é o formato — serviço ou provider —, é onde mora a regra: o reconhecimento (achar a identidade, conferir papel, conferir aprovação) pertence a `ProfessionalIdentity`, e o consumidor recebe um veredito. Um módulo de fora que injetasse o port e remontasse a regra estaria do lado errado da fronteira, ainda que nunca tocasse uma tabela. Ver [Emenda 2](#emenda-2--o-port-publicado-é-a-porta-e-a-regra-de-reconhecimento-fica-com-o-dono-2026-08-13-229).

`Provisioning` e `ProfessionalIdentity` são módulos distintos, e a fronteira entre eles é o que cada um prova. `Provisioning` prova acesso: quem entra e sob que papel nesta organização, contra o provedor de identidade e os vínculos no banco. `ProfessionalIdentity` prova responsabilidade técnica: quem responde por um laudo, contra o conselho competente. O único elo entre os dois é o identificador do usuário que a identidade profissional nomeia; nada mais atravessa. `Provisioning` não lê identidade profissional, e `ProfessionalIdentity` não cria, convida nem desabilita credencial de acesso. Ver [Emenda 1](#emenda-1--o-provisionamento-institucional-é-módulo-próprio-2026-08-13-200).

### 3. Fluxo canônico

```mermaid
flowchart LR
  ML["MarketLibrary"] --> AC["AppraisalCase"]
  NP["NormativePolicy"] --> ME["MethodExecution"]
  AC --> ME
  ME --> MV["Methods/<method>"]
  MV --> MR["MethodResultRef por avaliando"]
  PI["ProfessionalIdentity"] --> PA["ProfessionalAppraisal"]
  MR --> PA
  AC --> PA
  NP --> PA
  PA --> PC["PreparedConclusion + ReportAssembly"]
  PC --> RP["Report"]
  RP --> RV["ReportVersionRef + hashes"]
  RV --> PA
  PA --> CM["ConclusionManifest final"]
  NP --> MA["MethodAssurance"]
  MV --> MA
  PI --> MA
  CM --> MA
  RP --> MA
```

O grafo representa ownership e dependência semântica, não acesso direto a tabelas. Cada seta cruza a interface do módulo de destino com identificadores, revisões, versões e hashes explícitos.

`Provisioning` não aparece no grafo, e a ausência é deliberada: ele é pré-condição de acesso, não produtor de evidência. Cortar o acesso de alguém não desfaz laudo assinado, e nenhum hash desta cadeia cobre o estado da sua credencial.

A seta `PI --> PA` tem uma volta que o grafo não desenha porque ela não transporta evidência: quem afirmou algo sob uma credencial é avisado quando ela é verificada de novo. O anúncio não carrega consequência — `ProfessionalIdentity` não sabe o que foi afirmado sob a credencial, e quem escuta decide se algo deixou de valer. Ver [Emenda 4](#emenda-4--a-credencial-verificada-anuncia-e-quem-afirmou-sob-ela-reavalia-2026-08-14-316).

### 4. Vertical profunda por método

Cada método é uma vertical separável, ainda que atravesse TypeScript, protocolo e Python. Uma vertical é vinculada ao `MethodAssuranceContract` possuído por `MethodAssurance` e contém:

- a referência ao `MethodAssuranceContract` e a identidade exata da versão;
- compilador TypeScript que transforma referências confirmadas em comando canônico;
- schema neutro e versionado para o payload específico;
- implementação Python do cálculo;
- schema de resultado e evidência numérica;
- validação de falhas, diagnósticos, omissões e `skipped`;
- proveniência de busca/seleção quando o método possuir modelos candidatos;
- aplicação específica do snapshot normativo para produzir enquadramento candidato;
- casos dourados, invariantes e tolerâncias pré-registradas.

`MethodExecution` não conhece os campos internos de regressão, fatores, custo, renda, DEA ou redes. Ele conhece somente o envelope comum, referências, hashes, estado e política de entrega. Model selection/provenance não será um módulo global: na regressão comparativa pertence à respectiva vertical; em um método sem seleção, não existe interface artificial para preenchê-la.

### 5. Seam de execução NestJS-Python

O seam remoto usa um envelope canônico, discriminado e versionado. Semanticamente, o comando preserva:

```text
protocolVersion
executionId, organizationId, appraisalCaseId
methodId, methodVersion
methodContractSnapshot: canonicalContent | contentAddressedRef, sha256
normativeSnapshot: canonicalContent | contentAddressedRef, sha256
confirmedDraftRef, datasetSnapshotRef
subjectSet: subjectPropertyId + input projection
environment, engineVersion, seed/determinism policy
methodPayload
inputHash
```

O resultado devolve o mesmo escopo, status terminal, versão do motor, hash da entrada, artefatos comuns e um payload específico validado pela vertical. `Record<string, unknown>` pode existir apenas dentro de um adapter de serialização; nunca é a interface aprendida pelos módulos ou testes.

NestJS resolve e congela o perfil normativo e o contrato do método antes de enfileirar. O envelope transporta o conteúdo canônico inline ou uma referência endereçada por conteúdo disponível ao worker; em ambos os casos inclui o SHA-256 esperado. Python resolve somente essa referência imutável, valida conteúdo e hash e aplica os snapshots recebidos; não procura uma versão potencialmente diferente por identificador. Schemas, fixtures e vetores dourados demonstram interpretação equivalente nos dois runtimes.

Snapshot, registro de execução e job são gravados atomicamente. Falha de compilação, divergência de revisão/hash ou impossibilidade de enfileirar não deixa execução parcial. A entrega assíncrona pode ser repetida com idempotência, mas um resultado só é aceito quando o envelope inteiro coincide com a execução registrada.

### 6. Execução compartilhada e resultado por avaliando

Uma execução pode compartilhar amostra, ajuste, modelo e diagnósticos entre vários avaliandos. Sua saída, porém, produz um `MethodResultRef` imutável por `subjectPropertyId`, contendo hash e evidência target-scoped.

- `ExecutionRef` identifica o trabalho comum.
- `MethodResultRef` identifica o resultado de um método para um avaliando estável.
- decisão, laudo, assinatura e revisão nunca consomem uma projeção por posição, designação ou recência.
- `ProfessionalAppraisal` rejeita resultado cujo tenant, caso, avaliando, método, perfil, versão ou hash não coincida com o `ConclusionScope`.

Uma `ValuationDecision` pode referenciar um ou mais `MethodResultRef`. Adotar, rejeitar ou ponderar bases é decisão profissional explícita. Se a combinação for um cálculo reutilizável ou normatizado, ela constitui outra vertical de método com contrato e evidência próprios; não será escondida em um agregador genérico.

### 7. Evidência e artefatos

Não haverá módulo genérico de evidências. A evidência permanece com o módulo que conhece seu significado:

- `AppraisalCase` possui evidência documental, de vistoria e de formação do rascunho;
- cada vertical possui evidência numérica, diagnósticos e proveniência do método;
- `ProfessionalAppraisal` possui o manifesto de conclusão, assinatura, revisão e o pacote documental publicado;
- `Report` possui versões e artefatos renderizados;
- `MethodAssurance` possui a matriz de aplicabilidade, satisfação e governança.

O `ArtifactStore` apenas grava, lê e verifica bytes endereçados por conteúdo. Adaptadores de filesystem/objeto e in-memory satisfazem o mesmo port. Metadados e aplicabilidade não são inferidos do nome, caminho ou formato do arquivo.

### 8. Conclusão e laudo

`ProfessionalAppraisal` é o único módulo que fecha a unidade profissional. Seu coordenador consulta interfaces de leitura dos módulos produtores, verifica referências e hashes exatos e grava apenas seu próprio agregado. Ele não edita o caso, a execução, o perfil, a evidência ou o laudo em uma transação distribuída.

O fechamento é bifásico para não criar um ciclo entre manifesto e artefato:

1. `ProfessionalAppraisal` grava um `PreparedConclusion` imutável com escopo, referências produtoras, decisão e `ReportAssembly`. O assembly recebe representação canônica e `assemblyHash`; a identidade e a revisão esperadas do laudo também são reservadas.
2. `Report` aceita somente `PreparedConclusionRef + assemblyHash`, renderiza o assembly exato e grava uma `ReportVersion` imutável. Cada DOCX/PDF-A recebe `artifactHash`; `reportContentHash` cobre a versão, o `assemblyHash`, a versão do renderer e as referências/hashes dos artefatos, excluindo apenas o próprio campo de hash.
3. `ProfessionalAppraisal` verifica identidade, revisão, `assemblyHash`, `reportContentHash` e `artifactHash`. Então cria o `ConclusionManifest` final, que referencia a `ReportVersion` e recebe `manifestHash` próprio. O estado ainda não é `completed` enquanto assinatura ou revisão requerida estiver ausente.
4. Eventos imutáveis de assinatura e revisão vinculam `manifestHash`, `reportContentHash` e os `artifactHash` requeridos. Eles ficam fora do conteúdo do manifesto para não criar autorreferência. O registro concluído conserva também os hashes desses eventos.

`Report` não procura “último” imóvel, vistoria, snapshot, execução, resultado ou perfil; não decide o valor adotado; não registra revisão profissional nem aprovação institucional. Assinatura e revisão permanecem em `ProfessionalAppraisal`, vinculadas ao hash da versão renderizada e do manifesto.

### 9. Governança normativa e de assurance

`NormativePolicy` e `MethodAssurance` são módulos distintos.

- `NormativePolicy` prova qual fonte/perfil foi usado, preserva linhagem e resolve snapshot oficial ou personalizado.
- A vertical aplica regras específicas do método e produz conteúdo derivado/enquadramento candidato.
- `MethodAssurance` avalia o contrato e a matriz completa para derivar `homologable` ou `not_approved` e registrar aprovação, release e claim separadamente.

Perfis personalizados continuam incapazes de produzir claim oficial. Ausência, divergência, falha ou `skipped` obrigatório permanecem bloqueantes; nenhum módulo posterior converte omissão em evidência satisfeita.

Mudança material gera `MaterialChangeRecorded` no módulo proprietário, com versões, hashes, ator, instante e razão. O mesmo commit publica a nova referência corrente e o evento na outbox. Toda emissão ou consulta de release/claim atravessa um gate síncrono de currentness: `MethodAssurance` compara os hashes vinculados ao perfil com as referências correntes resolvidas nas interfaces dos módulos produtores. Divergência, lookup indisponível ou evento de impacto ainda não encerrado bloqueia imediatamente, independentemente do consumidor assíncrono.

Após o commit, a outbox entrega o fato a `MethodAssurance`, que registra a análise de impacto e as suspensões append-only para os escopos realmente afetados. Essa reação materializa a decisão e o histórico, mas não é o primeiro mecanismo de bloqueio. O produtor não atualiza diretamente perfis, releases ou claims alheios, e a governança não apaga o histórico produtor.

### 10. Coordenação e dados

Os módulos NestJS coordenam decisões imediatas por interfaces síncronas. Eventos/outbox são reservados para efeitos assíncronos, projeções e reações posteriores ao commit. Enquanto um módulo não tiver persistência — e portanto não houver commit ao qual ser posterior —, uma reação dessas pode ser entregue por chamada síncrona, com a divergência registrada em emenda; ver [Emenda 4](#emenda-4--a-credencial-verificada-anuncia-e-quem-afirmou-sob-ela-reavalia-2026-08-14-316).

- Cada módulo possui suas tabelas e seus repositórios/adapters.
- Outro módulo não escreve nem consulta diretamente essas tabelas; usa a interface publicada. Um repositório cujo token o módulo proprietário publica *é* interface publicada, desde que a regra que interpreta o que ele devolve permaneça com o proprietário; injetar o port e reconstruir a regra no consumidor é acesso cruzado com outro nome.
- Relações cruzadas carregam IDs, revisões e hashes, com FKs quando isso reforçar integridade sem transferir ownership.
- Uma transação pode coordenar gravações internas do mesmo módulo; leitura cruzada seguida de append local não autoriza mutação cruzada.
- Cálculo, renderização e análise de impacto usam outbox/fila idempotente.
- O fechamento profissional não depende de projeção eventualmente consistente para validar o manifesto.

### 11. Contratos e localização física

Há três níveis de interface compartilhada:

1. **Interfaces internas:** ficam junto do módulo proprietário em `apps/api/src/<capability>/` e não são exportadas como contrato público por conveniência de teste.
2. **REST/UI:** `packages/contracts/src/<capability>/` contém schemas de transporte consumidos por API e web, com exports segmentados; não possui workflow, persistência ou decisão de domínio.
3. **Entre runtimes:** `protocols/<seam>/<version>/` contém schemas neutros, fixtures e vetores dourados para execução e renderização.

Organização-alvo incremental:

```text
apps/api/src/
  appraisal-cases/
  market-library/
  normative-policy/
  method-execution/
  methods/<method>/
  professional-identity/
  professional-appraisals/
  reports/
  method-assurance/
  provisioning/                    # acesso institucional, fora do fluxo de laudo

services/analytics/src/aimob_analytics/methods/<method>/
services/reports/                  # adapter de renderização
services/worker/                   # adapter de transporte, sem semântica de domínio
packages/contracts/src/<capability>/
protocols/method-execution/<version>/
protocols/report-rendering/<version>/
```

A migração é incremental. Código novo nasce no módulo-alvo; comportamento atual é movido e substituído por fatias verticais verificadas, sem adicionar uma camada duplicada permanente. A estratégia de dados, cutover e tratamento dos registros legados será uma decisão própria posterior.

### 12. Alternativas rejeitadas

- **Módulos técnicos globais de compilação, proveniência, diagnóstico ou evidência:** espalhariam condicionais por método e exporiam uma interface quase tão complexa quanto as implementações.
- **Microserviço por domínio ou método:** acrescentaria consistência distribuída e operação sem existir uma necessidade de implantação independente que pague esse custo.
- **Um módulo central de evidências:** perderia semântica e ownership, tornando-se um agregado genérico de referências.
- **Laudo como orquestrador:** permitiria seleção por recência e faria apresentação decidir fatos profissionais.
- **Tudo em `@aimob/contracts`:** transformaria schemas de transporte em módulo-deus e criaria dependência de regras internas no frontend.
- **Contratos TypeScript/Python duplicados manualmente:** admitiriam drift silencioso entre cálculo, enquadramento e laudo.
- **Coordenação totalmente orientada a eventos:** introduziria consistência eventual em gates que precisam falhar imediatamente.
- **Acesso cruzado a repositórios/tabelas:** preservaria o acoplamento atual sob novos nomes. O que se rejeita é o consumidor alcançar o estado de outro módulo e interpretá-lo por conta própria — não a forma injetável em si, que é interface publicada quando a interpretação fica com o proprietário (ver [Emenda 2](#emenda-2--o-port-publicado-é-a-porta-e-a-regra-de-reconhecimento-fica-com-o-dono-2026-08-13-229)).

## Consequências

### Benefícios

- Cada onda acrescenta ou aprofunda verticais de método sem ampliar uma cadeia global de condicionais.
- Callers e testes usam as mesmas interfaces pequenas; fila, banco, arquivos e detalhes numéricos ficam atrás dos seams adequados.
- Um ajuste compartilhado pode servir vários avaliandos sem compartilhar indevidamente resultados, decisões ou laudos.
- Regras normativas e contratos chegam aos dois runtimes com identidade e hash iguais.
- Evidência, conclusão, laudo, homologabilidade, release e claim preservam ownership e histórico distintos.
- A evolução pode ocorrer dentro do monorepo e do banco atuais antes de qualquer extração física justificada.

### Custos e decisões posteriores

- Os módulos técnicos atuais precisarão ser migrados sem reinterpretar registros legados como conformes ou homologáveis.
- O pacote `@aimob/contracts` precisará ser segmentado e os protocolos neutros introduzidos progressivamente.
- Cada vertical exigirá contrato, schema, casos dourados, oráculo/invariantes, tolerâncias e adapter Python próprios.
- Provedores concretos de identidade, assinatura e ART/RRT ainda precisam ser pesquisados e decididos atrás dos ports definidos.
- SLA/SLO, RPO/RTO, retenção, backup, observabilidade e suporte permanecem decisões do perfil de release.

Esta ADR define arquitetura e interfaces, não implementa a migração, não escolhe provedores e não declara qualquer método, versão, perfil, release ou claim atual como homologado.

## Evidências e limites

- `apps/api/src/app.module.ts:49-128` compõe hoje controllers, serviços e repositórios técnicos em uma raiz única.
- `apps/api/src/dossier/dossier.repository.ts:3-24` reúne caso, vistoria, evidência, mercado e auditoria, apesar de o mercado possuir escopo organizacional diferente.
- `apps/api/src/model-runs/model-run.types.ts:17-113` concentra parâmetros específicos de regressão e busca dentro do registro genérico de execução, incluindo payload sem tipo específico.
- `apps/api/src/reports/report.service.ts:16-25,164-295` lê caso, dossiê, execução, resultado e armazenamento para montar o laudo, o que comprova o acoplamento que o `ConclusionManifest` deve remover.
- `services/worker/src/aimob_worker/handlers.py:28-47` já materializa o seam de transporte para regressão, busca e laudo, mas o dispatch conhece job types específicos.
- `packages/contracts/src/index.ts:1-1403` concentra contratos de várias capacidades em um único entrypoint.
- [ADR 0003](0003-professional-appraisal-aggregate.md) fixa conclusão por avaliando, manifesto e coordenação por referências exatas.
- [ADR 0004](0004-method-homologability-evidence.md) fixa `AssuranceProfile`, `MethodAssuranceContract`, matriz de evidências, falha fechada e gates separados.
- A decisão humana foi confirmada passo a passo e em síntese na issue [Definir os módulos profundos e seams da arquitetura-alvo](https://github.com/ale-arc/aimob-privado/issues/10).

Essas evidências demonstram a necessidade e a forma dos seams. Elas não provam que a arquitetura-alvo já esteja implementada nem que contratos, evidências ou validações externas ainda ausentes tenham sido satisfeitos.

## Emendas

Esta ADR é o registro corrente da arquitetura-alvo: quem precisa saber onde um módulo vive lê a tabela da seção 2 e a árvore da seção 11. Por isso ela é emendada no ponto, e não superada por inteiro. Uma ADR nova que corrigisse uma linha deixaria as outras onze seções desta valendo sem que ninguém as tivesse questionado, e quem abrisse a 0005 — que continua sendo a porta de entrada — leria a resposta revogada sem sinal de que ela mudou.

Emendar não autoriza reescrever em silêncio, que é justamente o que `docs/agents/domain.md` proíbe. Cada emenda registra abaixo o conflito que a motivou, o que o texto dizia antes, o que passou a dizer e qual decisão a substituiu. O que não estiver listado aqui permanece como foi aceito em 2026-08-01.

### Emenda 1 — o provisionamento institucional é módulo próprio (2026-08-13, #200)

**O conflito.** A [#178](https://github.com/ale-arc/aimob-privado/issues/178) criou `apps/api/src/provisioning/` com a porta do provedor de identidade, sua fake e o adaptador Keycloak; a [#182](https://github.com/ale-arc/aimob-privado/issues/182) e a [#185](https://github.com/ale-arc/aimob-privado/issues/185) penduraram convite, reenvio e gestão de membros nessa fronteira. O nome vem do glossário — `CONTEXT.md` define "Provisionamento institucional" —, mas a organização-alvo da seção 11 não listava o módulo, e a interface externa que a seção 2 atribuía ao `ProfessionalIdentity`, "verificar uma identidade/credencial por ports externos", lida ao pé da letra reivindicava o ato que a porta nova executa. Nem o doc da porta nem uma ADR nova explicitaram o conflito, como `docs/agents/domain.md` exige.

**A decisão.** `Provisioning` é um módulo profundo próprio, ao lado de `professional-identity/`, e não uma capacidade dentro dele. Quatro razões:

1. **Provam coisas diferentes, contra autoridades diferentes.** `Provisioning` responde "esta pessoa entra, e sob que papel nesta organização?", contra o provedor de identidade e `role_assignments`. `ProfessionalIdentity` responde "esta pessoa responde tecnicamente, e o conselho confirma?", contra CREA/CAU. O glossário já separa as duas: `CONTEXT.md` diz que o usuário "não é, por si só, membro de organização nenhuma, nem identidade profissional".
2. **O que produzem tem tempo de vida oposto.** Acesso é revogável e nunca entra em evidência — desabilitar credencial não desfaz laudo assinado. Fato de verificação é imutável e é exatamente o que entra na cadeia: ART/RRT, manifesto, `signatureHash`. Fundir os dois poria o módulo que sela responsabilidade técnica a também cuidar de reset de senha, e uma indisponibilidade do Keycloak passaria a ter a aparência de credencial profissional em falta.
3. **Os papéis colidem no nome, não no significado.** `reviewer` como papel de membro autoriza rotas; `reviewer` como `ProfessionalRole` da identidade verificada carrega registro e jurisdição, e é esse que a política profissional consome. Um módulo único teria de sustentar os dois sentidos sob a mesma palavra.
4. **A separação já se paga.** O provisionamento tem porta externa, configuração, persistência e testes próprios, e nada do fluxo de laudo os consome. O critério da seção 1 — extrair para workspace package só com um segundo consumidor real — continua valendo e continua não satisfeito: esta emenda decide *ownership*, não empacotamento. `provisioning/` permanece em `apps/api/src/`.

A fronteira é o identificador do usuário, e nada mais atravessa.

**O que mudou no texto.**

| Seção | Antes | Depois |
| --- | --- | --- |
| 2, linha `ProfessionalIdentity` | "Identidades, registros, ... \| Verificar uma identidade/credencial por ports externos e devolver referência de evidência verificável" | "Identidades **profissionais**, registros, ... \| Verificar uma **credencial profissional junto ao conselho competente** por ports externos ..." — os "ports externos" sempre foram os conselhos; a redação apenas não excluía o provedor de identidade |
| 2, tabela | sem linha para provisionamento | linha `Provisioning` acrescentada, com ownership e interface externa |
| 2, após a tabela | — | parágrafo declarando a fronteira entre os dois módulos |
| 3, após o grafo | — | parágrafo registrando que `Provisioning` está fora do fluxo canônico por decisão, não por omissão |
| 11, organização-alvo | árvore sem `provisioning/` | `provisioning/` acrescentado, marcado como fora do fluxo de laudo |

Nada de comportamento mudou: a emenda é registro. O código que a #178, a #182 e a #185 escreveram já estava do lado certo da fronteira que esta emenda declara.

### Emenda 2 — o port publicado é a porta, e a regra de reconhecimento fica com o dono (2026-08-13, #229)

**O conflito.** Havia duas portas para o mesmo acervo de identidades profissionais verificadas, e o código usava as duas: `ProfessionalAssuranceValidationService` injetava `ProfessionalIdentityService`, enquanto `ConclusionPipelineService` injetava o port `PROFESSIONAL_IDENTITY_REPOSITORY` diretamente. A segunda forma foi decidida de propósito pela [#192](https://github.com/ale-arc/aimob-privado/issues/192) — as identidades passariam a viver atrás de um provider injetável, com critério de aceite dedicado a um segundo serviço injetando o port e listando as identidades de um tenant — e a [#193](https://github.com/ale-arc/aimob-privado/issues/193) foi o primeiro consumidor real desse critério.

Só que esta ADR dizia outra coisa. O Contexto nomeia como problema a ser deixado para trás exatamente a forma da segunda porta — módulos que "expõem repositórios próprios, enquanto o fluxo de laudo consulta vários deles" —, a seção 10 mandava usar "a interface publicada", e a seção 12 rejeitava "acesso cruzado a repositórios/tabelas". Nem a #192 nem a #193 explicitaram o conflito, como `docs/agents/domain.md` exige. Esta emenda é a dívida que elas deixaram, na ocasião que a própria seção 1 previa: o segundo consumidor real agora existe.

**A decisão.** O port de leitura publicado por `ProfessionalIdentity` é a porta legítima para outro módulo consultar identidades verificadas. A #192 fica confirmada, não desfeita. A condição, que é o que faltava dizer: **a regra de reconhecimento pertence ao módulo dono**. Achar a identidade, conferir a quem pertence, conferir o papel e conferir a aprovação são perguntas de `ProfessionalIdentity`; o consumidor recebe um veredito, nunca uma lista para filtrar.

O eixo não é *serviço contra provider*. O achado que decidiu isto foi que os dois consumidores estavam trocados em relação à leitura ingênua da ADR. `ConclusionPipelineService`, que injetava o port, entregava-o a `requireApprovedArtRrtProfessional` — função que mora em `professional-identity/` — e portanto preservava o ownership. `ProfessionalAssuranceValidationService`, que usava o serviço e parecia conforme, buscava a identidade por `id`, conferia o papel e chamava `isProfessionalApproved` dentro de si: uma segunda cópia da regra, livre para divergir da borda que sela a ART/RRT. A forma da injeção não distinguia os dois casos; onde a regra mora, sim.

Duas consequências práticas:

- O escopo por organização deixa de ser esquecível. As funções de reconhecimento recebem o repositório e a organização, nunca uma lista já materializada por quem pergunta — é assim que a identidade de outro tenant permanece indistinguível da inexistente em todas as bordas.
- `ProfessionalIdentityService` continua sendo a porta do que só ele faz: verificar credencial junto ao conselho, e servir a rota HTTP do próprio módulo. Ele não é intermediário obrigatório para leitura.

As duas funções de reconhecimento são irmãs por lugar, não por construção, e a assimetria é conhecida: `requireApprovedArtRrtProfessional` delega o veredito a `checkArtRrtProfessional`, nos contratos, enquanto `requireApprovedReviewerIdentity` o resolve no próprio módulo. A seção 11 diz que `packages/contracts/` "não possui workflow, persistência ou decisão de domínio", então quem está na forma-alvo é a função nova. `checkArtRrtProfessional` foi para os contratos na [#171](https://github.com/ale-arc/aimob-privado/issues/171) porque duas bordas e um resolvedor de política precisavam da mesma autoridade; o reconhecimento do revisor tem uma borda só.

A convergência, porém, não é a troca de lugar de um arquivo, e esta emenda não a decide. `resolveProfessionalPolicy` também vive nos contratos e consome `checkArtRrtProfessional` ali mesmo, e `packages/contracts/` não pode importar de `apps/api/`: trazer a política da ART/RRT para dentro do módulo exigiria decidir antes o que acontece com o resolvedor. O que a seção 11 proíbe e o que os contratos hoje hospedam não coincidem, e a pergunta é maior que estas duas funções — se a política profissional é exceção declarada àquela regra, ou se o resolvedor é que está do lado errado. Fica registrada como aberta. *(Resolvido pela Emenda 6: a convergência migrou a política de julgamento para `apps/api/src/professional-identity/professional-policy.ts` e eliminou a assimetria).*

**O consumidor realinhado.** `ProfessionalAssuranceValidationService` passa a injetar `PROFESSIONAL_IDENTITY_REPOSITORY` e a chamar `requireApprovedReviewerIdentity`, nova função em `professional-identity/`. As quatro recusas e seus códigos HTTP são os de antes, verificados pelos e2e existentes sem alteração: identidade ausente ou de outra organização respondem 404 indistinguíveis; identidade de outro ator, papel diferente de revisor e credencial não aprovada respondem 400 com o motivo. A ordem das perguntas também se conserva — pertencimento antes do estado da credencial, para que quem aponta para a identidade de outra pessoa não receba diagnóstico sobre ela.

A fronteira e a disciplina de veredito são protegidas por verificação automática: regra de ESLint (`aimob-architecture/professional-identity-boundary`) e teste de arquitetura (`apps/api/test/professional-identity-boundary.spec.ts`), impedindo novos consumidores de contornar a porta ou reconstruir a regra (#260, ver `docs/professional-identity-boundary.md`).

**O que mudou no texto.**

| Seção | Antes | Depois |
| --- | --- | --- |
| 2, linha `ProfessionalIdentity` | interface externa só de verificação | acrescenta o reconhecimento para outro módulo, "como veredito, nunca como lista a filtrar" |
| 2, após a tabela | — | parágrafo declarando as duas superfícies publicadas e o critério que separa porta legítima de acesso cruzado |
| 10, segundo marcador | "Outro módulo não escreve nem consulta diretamente essas tabelas; usa a interface publicada." | acrescenta que um repositório cujo token o proprietário publica *é* interface publicada, desde que a regra fique com ele |
| 12, "Acesso cruzado a repositórios/tabelas" | rejeição sem qualificação | qualifica: rejeita-se interpretar o estado alheio por conta própria, não a forma injetável |

O Contexto não foi alterado. Ele descreve o acoplamento de 2026-08-01 — repositórios expostos e um fluxo de laudo que remontava estado a partir de vários — e continua verdadeiro como diagnóstico histórico. Esta emenda não o contradiz: distingue aquele acesso cruzado, em que o consumidor interpretava o estado alheio, de um port publicado cuja interpretação permanece com o dono.

### Emenda 3 — o nascimento da organização é ato do provisionamento (2026-08-13, #186)

**O conflito.** A [#186](https://github.com/ale-arc/aimob-privado/issues/186) implementou o bootstrap operacional — o comando que cria uma organização nova e provisiona seu primeiro `administrator` com convite, na forma que a [#162](https://github.com/ale-arc/aimob-privado/issues/162) decidiu — dentro de `provisioning/`, criando e, na compensação, desfazendo a linha de `organizations`. A tabela da seção 2 não dava a `Provisioning` nenhum pedaço de `organizations`, e a seção 10 manda que outro módulo não escreva nas tabelas de um dono. Só que `organizations` não tinha dono declarado para o ato de **existir**: `organization/` administra as configurações de uma organização que já existe (segregação, revisão, hash), e até aqui organizações nasciam por seed, fora de qualquer módulo. `CONTEXT.md` ganhou o termo "Bootstrap operacional" junto com a implementação; esta emenda registra onde o ato mora, como `docs/agents/domain.md` exige.

**A decisão.** O nascimento da organização — e somente ele — pertence a `Provisioning`. Três razões:

1. **O ato é indivisível do provisionamento do primeiro membro.** Sem UI de criação e sem super-admin (decisão da #162), uma organização sem o primeiro `administrator` convidado é inalcançável por qualquer borda; criá-la e provisioná-lo são um único ato operacional. A deleção compensatória da organização é a mesma disciplina da credencial: nada órfão fica para travar a nova tentativa.
2. **Não nasce um segundo dono para a administração corrente.** `organization/` continua sendo a borda das configurações da organização existente. O bootstrap toca a linha apenas no intervalo em que nenhuma outra borda a conhece — entre o INSERT e o desfecho do convite — e nunca a atualiza depois.
3. **A fronteira com `ProfessionalIdentity` não muda.** O elo continua sendo o identificador do usuário; inaugurar organização não lê identidade profissional.

**O que mudou no texto.**

| Seção | Antes | Depois |
| --- | --- | --- |
| 2, linha `Provisioning` | ownership sem `organizations`; interface "provisionar, convidar, desabilitar e reabilitar ... e resolver a situação observável da sua credencial" | ownership ganha "e o nascimento da própria organização (bootstrap operacional)"; interface ganha "e inaugurar uma organização com seu primeiro `administrator` convidado" |

Nada de comportamento muda além do que a própria #186 introduz; a emenda é o registro do ownership que a implementação assume.

### Emenda 4 — a credencial verificada anuncia, e quem afirmou sob ela reavalia (2026-08-14, #316)

**O conflito.** A [#316](https://github.com/ale-arc/aimob-privado/issues/316) precisava que um pacote documental já publicado deixasse de ser afirmado quando a credencial da ART/RRT que o publicou parasse de sustentá-lo. Nada na plataforma observava a credencial mudar de estado, e a issue nomeou as três formas possíveis de refazer a pergunta: a verificação notifica quem depende dela, uma varredura periódica, ou refazê-la só quando alguém consulta. A escolhida foi a primeira, e ela criou um port de saída em `ProfessionalIdentity` — `PROFESSIONAL_CREDENTIAL_OBSERVER` — que o módulo da conclusão implementa.

Isso contraria duas coisas escritas aqui. A seção 2 dava a `ProfessionalIdentity` interface externa apenas de verificar e de reconhecer, e as duas são de entrada: nada dizia que ele anuncia. A seção 3 desenha `PI --> PA` numa direção só, e o port acrescenta a aresta de volta. A seção 10, por sua vez, reserva "eventos/outbox ... para efeitos assíncronos, projeções e reações posteriores ao commit", e a notificação daqui é síncrona, dentro da requisição que verificou a credencial.

**A decisão.** `ProfessionalIdentity` publica uma terceira superfície: **o anúncio de que uma credencial foi verificada**. Ela não diz o que isso significa para ninguém — decidir se algo deixou de valer, e o que fazer a respeito, continua sendo de quem afirmou sob a credencial. Quatro razões:

1. **Quem afirmou é quem sabe o que a afirmação custa.** O módulo da identidade não conhece pacote publicado, e não deveria: um anúncio que já viesse com a consequência devolveria a `ProfessionalIdentity` a decisão que a Emenda 2 acabara de dar ao dono do ato.
2. **A alternativa é não detectar.** Refazer a pergunta só na consulta não detecta nada que ninguém olhe, e é justamente o pacote esquecido que interessa. A varredura periódica atrasa o relato por um intervalo que ninguém tem motivo para escolher.
3. **A reação é a mesma forma que a seção 9 já descreve.** Ali, mudança material vira fato no módulo produtor, e a reação do consumidor "materializa a decisão e o histórico, mas não é o primeiro mecanismo de bloqueio". Aqui é igual: o gate síncrono continua sendo a publicação, que recusa o pacote desamparado (#226); o relato sobre o que já saiu é append-only e não bloqueia nada.
4. **O anúncio é completo por construção.** O estado de uma credencial só muda por `verifyWithApi` e `verifyManualDualControl` — são os dois únicos caminhos que gravam a identidade —, e ambos anunciam. Nenhuma credencial muda de estado sem que quem dependia dela seja avisado.

**A divergência que fica registrada, e não resolvida.** A seção 9 entrega essa reação por outbox, e esta não: a entrega é uma chamada síncrona no fim da verificação. Não há outbox nesta borda hoje — a identidade profissional e o pipeline de conclusão guardam estado em memória, e não há commit para o qual ser posterior. Registrar em outbox uma reação que ninguém pode entregar de forma durável seria a aparência da forma-alvo sem a sua garantia. A consequência aceita é conhecida: uma falha ao relatar derruba a verificação que a disparou, quando o desejável seria a verificação valer e o relato ser reentregue. Quando a persistência destes dois módulos chegar, a entrega passa a ser a da seção 9, e a leitura já não depende dela — a superfície de consulta deriva a sustentação das credenciais de agora, e por isso nunca responde por um relato que não chegou.

A tensão que a Emenda 2 deixou aberta continua aberta e ganhou mais um caso: `assessPublishedBundleSupport` e `findArtRrtSupportLapses` nasceram em `packages/contracts/`, ao lado de `verifyManifestPublicationEligibility` e `resolveProfessionalPolicy`, porque consomem a mesma autoridade que já vive ali. A seção 11 diz que os contratos não possuem decisão de domínio; convergir isso continua exigindo decidir antes o que acontece com o resolvedor de política, que é maior que estas funções. *(Resolvido pela Emenda 6: as funções de publicação e suporte foram movidas para `apps/api/src/conclusion-pipeline/manifest-publication.ts`).*

**O que mudou no texto.**

| Seção | Antes | Depois |
| --- | --- | --- |
| 2, linha `ProfessionalIdentity` | interface externa de verificação e reconhecimento | acrescenta "e anunciar que uma credencial foi verificada, sem interpretar o que isso significa para quem escuta" |
| 3, após o grafo | — | parágrafo registrando a aresta de volta: quem afirmou sob uma credencial é notificado quando ela é verificada de novo |
| 10, primeiro parágrafo | eventos/outbox reservados para reações posteriores ao commit | acrescenta que uma reação pós-verificação pode ser síncrona enquanto o módulo não tiver commit nem outbox, com a divergência registrada |

O comportamento que a emenda cobre é o que a #316 introduz; o que ela decide é onde a notificação mora e por que a entrega ainda não é a da forma-alvo.

### Emenda 5 — o pacote documental publicado e a memória do relato pertencem à conclusão (2026-08-14, #332)

**O conflito.** A [#332](https://github.com/ale-arc/aimob-privado/issues/332) decidiu a forma
persistida dos acervos do pipeline de conclusão ([ADR
0014](0014-forma-persistida-do-pipeline-de-conclusao.md)), e para isso precisou dizer de
quem é cada tabela. A linha `ProfessionalAppraisal` da seção 2 nomeava manifesto,
assinatura, revisão profissional, estado de conclusão e supersessão — e mais nada. Dois
acervos que a [#316](https://github.com/ale-arc/aimob-privado/issues/316) criou ficaram sem dono
declarado: o **pacote documental publicado**, que o `CONTEXT.md` já define como estado
consultável da organização, e a **memória do que já foi relatado** sobre a sustentação
dele. O vínculo de ART/RRT ao manifesto também não estava na lista, embora a seção 8 já o
descrevesse como parte da responsabilidade que a conclusão sela. A
[#316](https://github.com/ale-arc/aimob-privado/issues/316) não explicitou a lacuna, como
`docs/agents/domain.md` exige.

**A decisão.** Os três pertencem a `ProfessionalAppraisal`. Três razões:

1. **Publicar é ato da conclusão, não do laudo.** O que a publicação confere são
   assinatura, vínculo de ART/RRT e hashes do manifesto — tudo que a seção 8 já põe neste
   módulo. `Report` "não decide o valor adotado, não registra revisão profissional nem
   aprovação institucional", e distribuir o pacote como evidência é da mesma família dos
   atos que ele não pratica.
2. **A memória do relato não é evidência, e por isso não é do dossiê.** A trilha de
   auditoria é quem registra cada mudança de sustentação, e ela é do dossiê. O que a
   conclusão guarda é a marca do que já disse, para que o relato seja ato e não repetição.
   Derivá-la da trilha seria o consumidor remontando regra sobre o estado de outro módulo,
   que é o que a Emenda 2 recusa.
3. **A aprovação institucional continua separada.** `institutional_approvals` referencia o
   manifesto e pertence à governança; publicar o pacote não é aprová-lo, e a ADR 0003 já
   separa as duas.

`conclusion-pipeline/` é onde essa posse hoje mora no código. A árvore da seção 11
continua apontando `professional-appraisals/` como destino, e mover o código é a migração
incremental que a própria seção já prevê — a emenda decide *ownership*, não localização.

**O que mudou no texto.**

| Seção | Antes | Depois |
| --- | --- | --- |
| 2, linha `ProfessionalAppraisal` | "…assinatura, revisão profissional, estado de conclusão e supersessão \| Preparar, concluir e registrar a supersessão…" | acrescenta ao ownership o vínculo de ART/RRT ao manifesto, o pacote documental publicado e a memória do relato sobre a sustentação; a interface externa ganha publicar o pacote e responder que pacotes a organização publicou, sob que responsabilidade técnica e se ela ainda os sustenta |
| 7, marcador `ProfessionalAppraisal` | "possui o manifesto de conclusão, assinatura e revisão" | acrescenta "e o pacote documental publicado" |

A seção 11 não foi alterada, e a divergência entre a árvore-alvo e o diretório atual
permanece registrada como está: `conclusion-pipeline/` continua fora dela por ser código a
mover, não um módulo novo. Nada de comportamento muda — a emenda é registro do ownership
que a #316 já assumia sem declarar.

### Emenda 6 — a política de identidade profissional vive com o domínio, não nos contratos (2026-08-25, #261)

**O conflito.** A seção 11 define que `packages/contracts/` contém esquemas Zod, DTOs e tipos de transporte, sem "workflow, persistência ou decisão de domínio". No entanto, as funções de julgamento da política de identidade profissional (`isProfessionalApproved`, `checkProfessionalCredential`, `checkArtRrtProfessional`, `checkProfessionalRoleSegregation`, `checkReviewerSegregation`, `resolveProfessionalPolicy`), bem como as de elegibilidade de publicação e sustentação (`verifyManifestPublicationEligibility`, `assessPublishedBundleSupport`), estavam hospedadas em `packages/contracts/`.

As Emendas 2 e 4 haviam registrado essa tensão como questão aberta: `packages/contracts/` não pode importar de `apps/api/`, gerando assimetria entre `requireApprovedArtRrtProfessional` (que delegava a contratos) e `requireApprovedReviewerIdentity` (que decidia no domínio).

**A decisão.** A regra da seção 11 é preservada estritamente: **`packages/contracts/` não hospeda decisões de domínio**. As políticas e decisões de julgamento de identidade profissional pertencem ao módulo `apps/api/src/professional-identity/` (em `professional-policy.ts`), e as decisões de publicação documental pertencem a `apps/api/src/conclusion-pipeline/` (em `manifest-publication.ts`).

1. **`packages/contracts/` permanece puro.** Mantém apenas esquemas Zod, tipos/interfaces de DTO, e funções canônicas determinísticas de formatação e cálculo de hash (`formatProfessionalRegistration`, `declaresSameProfessionalRegistration`, `professionalIdentityId`, `calculateArtRrtSignatureHash`, `artRrtBindingIdFromSeal`, `professionalVerificationStateFromRegistryStatus`).
2. **Simetria nas funções de reconhecimento.** `requireApprovedArtRrtProfessional` e `requireApprovedReviewerIdentity` tornam-se plenamente simétricas: ambas residem em `apps/api/src/professional-identity/`, recebem o repositório/tenant e consomem as regras puras de decisão de domínio de `professional-policy.ts`.
3. **Regras de publicação e sustentação com o módulo de conclusão.** `verifyManifestPublicationEligibility`, `assessPublishedBundleSupport`, `findManifestArtRrtBindings` e `findArtRrtSupportLapses` passam a residir em `apps/api/src/conclusion-pipeline/manifest-publication.ts`, consumindo `checkSealedProfessionalCredential` e `describeArtRrtProfessionalRefusal` diretamente de `professional-identity/professional-policy.js`.

**O que mudou no texto.**

| Seção | Antes | Depois |
| --- | --- | --- |
| Emenda 2 & Emenda 4 | Tensão aberta sobre localização de `resolveProfessionalPolicy` e `checkArtRrtProfessional` | Resolvida: regras de domínio migradas para `apps/api/src/professional-identity/` e `apps/api/src/conclusion-pipeline/` |
| Seção 11 | `packages/contracts/` sem workflow nem decisões de domínio | Reafirmada e restabelecida integralmente |

