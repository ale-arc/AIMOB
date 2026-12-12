# ADR 0036: fronteira documental Rust e adapters externos

- Status: Accepted; worker, armazenamento remoto e conversão por Gotenberg e veraPDF suspensos pela [ADR 0042](0042-arquitetura-offline-tauri-sqlite.md)
- Data: 2026-08-30
- Escopo: montagem e selamento de DOCX/PDF-A, contratos documentais, armazenamento, conversão, validação, reprodução e retirada do renderer Python

## Contexto

A [ADR 0032](0032-rust-como-runtime-alvo-do-backend-e-do-motor.md) tornou Rust a única linguagem server-side do estado-alvo, preservando os módulos profundos e os seams da [ADR 0005](0005-target-architecture-deep-modules-and-seams.md). A [ADR 0034](0034-topologia-de-execucao-e-isolamento-dos-executaveis-rust.md) reservou ao perfil `documents` do worker a geração, conversão, validação e publicação de artefatos, mas deixou aberta a fronteira entre o domínio Rust e Gotenberg, LibreOffice e veraPDF. A [ADR 0035](0035-preservacao-historica-e-compatibilidade-na-migracao-rust.md) já proibiu regenerar ou rehashar artefatos históricos sob a identidade anterior.

O fluxo produtivo atual possui boas garantias: o NestJS congela o payload, o PostgreSQL conserva job e versão do relatório, o Python gera DOCX determinístico, o armazenamento usa SHA-256 e a transição terminal vincula os artefatos. Também possui riscos que não podem atravessar a migração:

- o worker usado no Compose não instala veraPDF e o código pode declarar `validation_status = "passed"` quando o validador não existe;
- a conclusão do job confia em campos do manifesto sem reler todos os bytes e a evidência externa;
- versões, digests, fontes, opções e resultados dos adapters não integram a proveniência da versão documental;
- `report_versions.content_hash`, o `reportContentHash` da arquitetura-alvo e o caminho experimental `report-exchange` usam significados incompatíveis de hash;
- o `report-exchange` atual fabrica caminhos, tamanhos e hashes sem publicar artefatos reais;
- erros transitórios, não conformidade determinística e incidentes de integridade recebem tratamento de retry insuficientemente distinto.

A decisão foi confirmada em sessão HITL de wayfinding em [Definir a fronteira documental Rust e os adapters externos](https://github.com/ale-arc/aimob-privado/issues/430). Ela especifica responsabilidades e invariantes; não implementa o renderer Rust nem promove qualquer build.

## Decisão

### 1. `Report` em Rust possui a semântica e o DOCX

O módulo profundo `Report`, preservado da ADR 0005, é a única autoridade server-side da produção e do selamento da `ReportVersion`. Ele possui:

- os comandos documentais e suas variantes por `reportKind`;
- a validação da `ReportAssembly` e de suas referências seladas;
- conteúdo, ordem, formatação, tabelas, figuras e regras de apresentação;
- geração e normalização determinística do pacote DOCX;
- protocolo dos adapters, classificação das falhas e idempotência;
- hashes, `ReportProductionManifest`, selamento e leitura verificada dos artefatos.

Não será criado um módulo concorrente `Documents`. O worker é transporte e executor do perfil `documents`; ele não remonta a semântica do relatório nem coordena etapas internas por conta própria. O `ArtifactStore` permanece port de infraestrutura: grava, lê e verifica bytes, mas não decide o que constitui laudo, versão, evidência ou selamento.

O renderer Rust não calcula estatística, escolhe resultado, adota valor, conclui avaliação, assina ou aprova. Ele formata somente fatos e referências que a montagem canônica já declarou.

### 2. Comandos e espécies de relatório são versionados

O protocolo documental possui JSON Schemas Draft 2020-12 canônicos, conforme a decisão de contratos do mapa. Tipos e validadores TypeScript/Rust são projeções; decisões de domínio permanecem no módulo Rust.

O comando é discriminado por `reportKind`:

- laudos `full` e `simplified` partem de `PreparedConclusionRef + assemblyHash`;
- `projection` parte de uma montagem própria, versionada e selada, vinculada à execução congelada, ao avaliando estável e à decisão profissional que descreve, sem participar do ciclo de revisão do laudo.

Toda variante carrega identidade, revisão, referências produtoras e hashes explícitos. `Report` nunca procura “último” caso, amostra, execução, resultado, avaliando, perfil ou decisão para completar uma montagem.

### 3. `ReportVersion` é o agregado documental canônico

Uma `ReportVersion` pode estar em geração ou falhar sem possuir artefatos autoritativos. Quando alcança o selamento técnico — estado `ready` ou qualquer estado profissional posterior que preserve os mesmos artefatos — ela contém exatamente:

1. uma montagem canônica e seu `assemblyHash`;
2. um `ReportRenderingProfile` e seu hash;
3. um DOCX imutável;
4. um PDF conforme ao perfil inicial PDF/A-2b;
5. hashes dos dois artefatos;
6. evidência estruturada de validação PDF/A;
7. `ReportProductionManifest` e `reportContentHash` versionados.

DOCX e PDF/A não são selados separadamente. CSV, JSON e XLSX pertencem a protocolos de exportação versionados e a artefatos próprios; não transformam `ReportVersion` em pacote genérico de cinco formatos.

O caminho fictício atual de `report-exchange` será descontinuado depois que seus consumidores forem inventariados e migrados. A capacidade legítima de intercâmbio converge para contratos versionados: quando pedir DOCX ou PDF/A, referencia ou recupera os bytes reais da `ReportVersion`; nunca fabrica caminhos, tamanhos, hashes ou um segundo veredito de aprovação.

### 4. Pipeline de produção

Uma tentativa documental percorre uma única cadeia:

```text
comando versionado e referências seladas
  -> ReportAssembly validada
  -> DOCX Rust normalizado e validado
  -> candidato PDF/A por conversor selecionado
  -> evidência veraPDF estruturada
  -> hashes e ReportProductionManifest calculados por Rust
  -> bytes candidatos no ArtifactStore
  -> selamento terminal em PostgreSQL
```

Antes da conversão, Rust reabre os bytes DOCX e verifica os invariantes OPC/OOXML aplicáveis: contêiner ZIP limitado, partes e content types obrigatórios, relationships válidos, ausência de macros e vínculos externos, recursos incorporados, tamanhos e hash recalculado. Sucesso do serializer ou do LibreOffice não substitui essa conferência.

O conversor recebe somente um DOCX imutável e produz um candidato PDF. O validador recebe somente o candidato e produz evidência; nenhum dos dois recebe credencial PostgreSQL, chave final, URL pública ou autoridade de selamento.

### 5. Perfil de produção documental

O `ReportRenderingProfile` é canônico, versionado e selado. Conforme o tipo de relatório, identifica no mínimo:

- versão/hash dos schemas do comando e da montagem e da política PDF/A;
- build e hash do renderer Rust;
- templates, imagens, figuras e demais recursos por hash;
- pacote de fontes, locale, timezone e regras de formatação;
- adapter de conversão, imagem/digest, versão do Gotenberg e do LibreOffice e opções efetivas;
- adapter de validação, versão do veraPDF, ruleset/flavour e configuração;
- limites de entrada, saída, páginas, memória, processos, fila, deadline, cancelamento e tentativas.

Uma mudança capaz de alterar conteúdo, paginação, bytes, evidência ou interpretação cria outro perfil e exige a qualificação aplicável. Nenhum adapter usa default operacional invisível para dimensão que integre o perfil.

### 6. Conversão por Gotenberg/LibreOffice

O perfil inicial de produção usa Gotenberg, pinado por digest e atrás da rede interna, encapsulando LibreOffice para converter exatamente um DOCX em um PDF/A-2b candidato. O request possui deadline, limites, media types e tamanho explícitos; a resposta é conferida quanto a status, tipo, tamanho, parseabilidade e trace.

LibreOffice direto constitui outro adapter e outro perfil qualificado. Ele usa workspace e `UserInstallation` exclusivos por tentativa, timeout externo e encerramento da árvore de processos. Não existe fallback silencioso Gotenberg → `soffice` ou no sentido inverso. Trocar o adapter é decisão operacional explícita, com proveniência e qualificação próprias.

Templates e montagens incorporam seus recursos. Gotenberg e LibreOffice não buscam imagens, fontes ou conteúdo na rede. O serviço fica sem egress, não recebe URLs remotas e opera com CPU, memória, PIDs, fila e armazenamento temporário limitados.

### 7. Validação obrigatória pelo veraPDF

Solicitar exportação PDF/A-2b não prova conformidade. O veraPDF valida o PDF exato com flavour e ruleset declarados. A saída bruta do processo é preservada como um blob protegido `VeraPdfReport`; o SHA-256 de seus bytes é `rawReportHash`. O parser Rust produz separadamente um `ValidationReceipt` canônico, que registra:

- hash do PDF validado;
- ferramenta, versão/build e configuração;
- flavour e ruleset;
- conclusão de conformidade e contagens de jobs, parsing, criptografia, memória e exceções;
- código de saída, instante, duração e `rawReportHash`;
- referência protegida ao `VeraPdfReport` e aos demais receipts da tentativa.

`validationEvidenceHash` é calculado somente sobre o `ValidationReceipt`, excluindo o próprio hash e `reportContentHash`. O receipt referencia o blob bruto por `rawReportHash`; o blob não referencia o receipt. O `ReportProductionManifest` referencia ambos pelos hashes correspondentes, sem ciclo autorreferente.

Aprovação exige um único PDF, o flavour esperado, `isCompliant = true` e ausência de job falho, parse incompleto, criptografia indevida, exaustão de memória ou exceção do validador. Saída ausente, humana ou ambígua; relatório inválido; versão desconhecida; timeout; OOM; ou validador indisponível falham fechado.

O primeiro perfil executa o veraPDF como CLI pinada e verificada na imagem do worker `documents`, em subprocesso isolado, offline e limitado. Um sidecar ou serviço próprio só será introduzido quando existir segundo consumidor real ou medição de escala que pague a complexidade.

### 8. Identidades e hashes não são intercambiáveis

O significado histórico de `report_versions.content_hash` permanece como nasceu. Ele não é renomeado semanticamente, recalculado ou reinterpretado como a identidade nova.

Novos contratos distinguem:

- `assemblyHash`, sobre a montagem canônica;
- `renderingProfileHash`, sobre o perfil efetivo;
- `docxSha256` e `pdfaSha256`, sobre os bytes exatos;
- `validationEvidenceHash`, sobre o `ValidationReceipt` canônico;
- `reportContentHash`, sobre a identidade da versão, montagem, perfil, referências e hashes dos artefatos e da validação, excluindo o próprio campo;
- `hashFamily`, que identifica canonicalização, codificação, composição e algoritmo.

Somente `Report` resolve os artefatos persistidos, relê os bytes, recalcula os hashes e constrói `ReportProductionManifest` e `reportContentHash`. Frontend, adapters e chamadores fornecem identidades e intenção; nunca fornecem hashes autoritativos para serem selados sem resolução.

A chave de idempotência documental deriva de organização, `reportVersionId`, `assemblyHash` e `renderingProfileHash`. Tentativa e job possuem identidades próprias. Repetir a mesma intenção reutiliza o resultado já selado; reutilizar a chave com intenção divergente produz conflito. Conclusão exige lease/fence vigente e compare-and-swap sobre estado, epoch e `ReportProductionManifest` esperado.

O job persiste `renderingProfileHash` e as capacidades requeridas. Cada worker `documents` anuncia a allowlist exata de perfis/capacidades que pode executar, e o claim PostgreSQL filtra atomicamente classe, `job_type` e perfil antes de adquirir o lease. Worker incompatível não reivindica o job para depois falhá-lo. Uma troca de perfil mantém um worker elegível ainda operacional para o perfil anterior até drenar seus jobs ou encaminha explicitamente o trabalho a outro worker produtivo compatível; ausência de executor elegível é bloqueio operacional observável, não estado terminal fabricado.

### 9. Selamento é atômico; armazenamento anterior é candidato

Uma única transação terminal PostgreSQL confere fence, job, versão, montagem, perfil e `ReportProductionManifest` e grava:

- referências e hashes dos artefatos;
- evidência de validação e seus receipts;
- `reportContentHash` e estado selado da `ReportVersion`;
- resultado terminal do job;
- evento/outbox imutável de selamento.

Qualquer falha reverte o ato. Gravar bytes no `ArtifactStore` antes do commit não os torna autoritativos; eles permanecem candidatos ou órfãos invisíveis. Um reconciliador identifica objetos sem referência e executa coleta somente depois de janela de segurança e nova verificação. A coleta de órfãos nunca remove artefato referenciado, histórico ou sujeito a retenção.

Esse selamento técnico pertence a `Report`. Ele não distribui o laudo como evidência, não cria o **pacote documental publicado**, não confere assinatura ou ART/RRT e não substitui o ato posterior de `ProfessionalAppraisal` definido na ADR 0005.

Adapters não escolhem chave final nem recebem credenciais do armazenamento. Rust deriva chaves privadas endereçadas por conteúdo, verifica criação sem sobrescrita e recusa colisão ou conteúdo divergente.

### 10. Falhas, retries, cancelamento e readiness

As bordas publicam códigos estáveis e mensagens redigidas. Evidência técnica bruta permanece protegida e endereçada por hash; payloads, dados pessoais e conteúdo documental não entram em logs operacionais.

Somente falhas classificadas como transitórias — transporte indisponível, sobrecarga, timeout recuperável ou falha temporária do engine — recebem retry limitado com backoff e jitter. Entrada inválida, HTTP 400, DOCX inválido, saída inválida, não conformidade PDF/A, divergência de hash e colisão CAS são terminais para o job lógico. Integridade contraditória abre incidente e nunca vira simples retry.

Perda do lease, fence/epoch obsoleto ou incompatibilidade entre o perfil exigido e a capacidade efetiva encerram somente a tentativa local obsoleta. O worker stale não grava falha nem qualquer outro estado terminal; o job permanece como está no PostgreSQL e volta a ser elegível à recuperação pelo lease e por um worker compatível.

Cancelamento interrompe HTTP e subprocessos cooperativamente e respeita a drenagem limitada da ADR 0034; intenção de cancelar não fabrica estado terminal.

Um worker `documents` só fica ready quando PostgreSQL/fila, `ArtifactStore`, conversor e veraPDF estão disponíveis sob identidades e configurações compatíveis com cada perfil anunciado. Incompatibilidade de versão, digest, fonte, ruleset ou limite obrigatório remove esse perfil da allowlist de claims; não degrada para outro adapter nem consome trabalho incompatível.

### 11. Download, ausência e integridade

Clientes usam endpoint lógico, estável e tenant-scoped. Chaves do armazenamento permanecem privadas e não são identidade pública. URL assinada curta só pode ser mecanismo de entrega quando o storage garante objeto imutável/versionado, expõe checksum confiável e a emissão confere versão e checksum contra o `ReportProductionManifest`; a URL vincula o objeto exato e continua sem alterar identidade, autorização ou contrato. Sem essas garantias, a API entrega por streaming verificado.

Toda leitura servida pela API verifica referência, tamanho, media type e SHA-256 antes de entregar; a emissão de URL assinada satisfaz a conferência específica do parágrafo anterior. A superfície pública preserva a indistinguibilidade necessária entre inexistência e acesso de outro tenant. Internamente, objeto ausente e conteúdo divergente produzem estados e eventos distintos: indisponibilidade não é incidente de integridade, e corrupção nunca é mascarada como regeneração. A superfície arquivística autorizada pode expor essa classificação sem vazar o payload.

### 12. Equivalência, determinismo e história

A substituição Python → Rust exige equivalência semântica, estrutural e visual sobre corpus representativo de `full`, `simplified` e `projection`, incluindo Unicode, formatação brasileira, tabelas, figuras, ausência numérica e condições de falha. O DOCX deve ser byte-determinístico dentro do mesmo `ReportRenderingProfile`.

Não se presume que LibreOffice produza o mesmo PDF byte a byte entre runtimes, plataformas ou perfis. A identidade autoritativa é o SHA-256 dos bytes efetivamente validados e selados. Testes entre renderers comparam conteúdo, estrutura, paginação/layout, imagens e conformidade PDF/A; hash bruto só é oráculo quando o ambiente selado comprovar essa estabilidade.

Documentos históricos continuam sendo servidos pelos bytes e hashes originais. Artefato ausente não é regenerado sob a referência antiga. Quando a reprodução depender do renderer Python ou de versões aposentadas dos adapters, a cápsula arquivística da ADR 0035 preserva o produtor e o ambiente exatos, isolados e sem credenciais produtivas. Depois que Rust se tornar autoritativo e a custódia aplicável estiver comprovada, FastAPI, renderer Python e seus caminhos operacionais são retirados; não permanecem como fallback.

## Matriz de responsabilidades

| Responsabilidade | Autoridade |
| --- | --- |
| Seleção dos fatos profissionais | módulos produtores e `ProfessionalAppraisal`, antes da montagem |
| Montagem, conteúdo, layout, figuras e DOCX | `Report` em Rust |
| Estado, idempotência, `ReportProductionManifest` e selamento | `Report` em Rust + transação PostgreSQL |
| Bytes e verificação de armazenamento | `ArtifactStore` atrás do port Rust |
| Conversão DOCX → candidato PDF/A | perfil Gotenberg/LibreOffice selecionado |
| Validação técnica PDF/A | veraPDF sob adapter Rust |
| Significado, assinatura, revisão e aprovação | módulos profissionais/governança, nunca adapters |
| Reprodução histórica do produtor aposentado | leitor/cápsula arquivística identificados |

## Alternativas recusadas

- **Manter o renderer Python como componente permanente:** viola o destino de linguagem única no servidor e conserva semântica documental fora do módulo dono.
- **Gerar DOCX ou interpretar domínio dentro do Gotenberg/LibreOffice:** conversores não possuem o contrato profissional nem a montagem canônica.
- **Selar DOCX antes do PDF/A:** cria versão parcial e permite que revisão ou download observem um conjunto que não satisfez seu contrato.
- **Tratar a intenção PDF/A ou `validation_status = passed` como prova:** reproduz o falso positivo atual quando o validador falta.
- **Fallback automático entre conversores:** mistura perfis e proveniências e pode produzir bytes distintos sob a mesma identidade.
- **Aceitar hashes enviados pelo cliente:** permite selar referências que o servidor não resolveu nem verificou.
- **Reusar o `content_hash` histórico para a família nova:** altera o significado da história e conflita com leitores existentes.
- **Exigir identidade de bytes Python–Rust ou de todo PDF regenerado:** confunde equivalência documental com estabilidade não prometida pelo conversor.
- **Migrar o `report-exchange` fictício como pipeline paralelo:** duplica autoridade e transforma metadados simulados em evidência.
- **Criar sidecar veraPDF preventivamente:** acrescenta operação e protocolo sem segundo consumidor ou medição que o justifique.
- **Regenerar artefato histórico ausente na mesma referência:** substitui evidência por bytes de outro produtor.

## Consequências e decisões posteriores

- O estado-alvo preserva somente Rust como implementação documental server-side; Gotenberg, LibreOffice e veraPDF permanecem ferramentas externas sem autoridade de domínio.
- O worker `documents` precisa de imagem e perfil reproduzíveis, com adapters e fontes pinados e comprovados antes de readiness.
- Persistência e contratos terão de separar o hash legado das novas famílias e impedir hashes de artefato fornecidos pelo chamador.
- O caminho `report-exchange` exigirá inventário e migração explícita de consumidores antes da retirada.
- Reconciliação/GC de órfãos e custódia das cápsulas tornam-se obrigações operacionais mensuráveis.
- [Definir os gates locais e o critério de prontidão da migração](https://github.com/ale-arc/aimob-privado/issues/431) definirá comandos, thresholds, corpus, evidência e aprovação necessários para qualificar esta fronteira; esta ADR não promove o renderer Rust.
- A decisão não implementa schemas, renderer, adapters, banco, fila, armazenamento ou retirada de runtime.
