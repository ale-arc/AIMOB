# ADR 0035: Preservação histórica e compatibilidade na migração Rust

- Status: Accepted; estratégia de migração incremental substituída pela [ADR 0040](0040-reconstrucao-rust-supabase.md); contratos HTTP e linhagem do PostgreSQL suspensos pela [ADR 0042](0042-arquitetura-offline-tauri-sqlite.md)
- Data: 2026-08-30
- Escopo: contratos HTTP e de intercâmbio, PostgreSQL, identidades, execuções, resultados e artefatos durante a substituição de NestJS/Python por Rust

## Contexto

A migração definida na [ADR 0032](0032-rust-como-runtime-alvo-do-backend-e-do-motor.md) substitui incrementalmente todas as implementações server-side por Rust, mas não autoriza reinterpretar a história do AIMOB. O banco já contém snapshots, execuções, resultados, auditoria e relatórios imutáveis; a API publicada possui comportamento observável ainda não congelado integralmente em OpenAPI; e a identidade dos registros depende de mais de uma canonicalização e de algoritmos históricos que não podem ser corrigidos retroativamente.

O risco principal não é somente perder linhas. Uma migração pode conservar os valores aparentes e ainda quebrar URLs, erros, ordenações, famílias de hash, cadeias de auditoria, referências a objetos, capacidade de leitura ou o significado sob o qual um resultado foi aprovado. Esta decisão define o que preservar e como distinguir compatibilidade, limitação histórica e incidente de integridade.

## Decisão

### 1. O fato histórico permanece como nasceu

Payloads, snapshots, comandos, execuções, resultados, eventos, decisões, manifests e artefatos históricos permanecem imutáveis em conteúdo, identidade, selo e referências. Eles não são reserializados no formato Rust, reclassificados sob o contrato corrente nem rehashados.

Uma correção cria um novo registro que supersede ou invalide explicitamente o anterior. Backfills podem acrescentar metadados somente quando forem determinísticos, idempotentes e comprováveis, com proveniência e reconciliação de contagens. Ambiguidade produz `unknown` em metadado separado; nunca a versão considerada mais provável.

A leitura separa as condições que a palavra `legacy` esconderia:

- registro verificável sob sua identidade original;
- protocolo superado ainda legível por leitor histórico identificado;
- selo superado, quando a família do selo já não pode ser reproduzida;
- registro histórico opaco por falta de protocolo ou leitor comprovado;
- fato supersedido por correção ou invalidação explícita;
- falha de integridade, quando conteúdo e selo divergem;
- dependência ou artefato indisponível.

Opacidade não é adulteração. Falha de integridade não é simples incompatibilidade. Protocolo superado, selo superado e fato supersedido são condições distintas. Um registro opaco permanece consultável dentro do que seus fatos sustentam, mas não fundamenta reprodução, requalificação, aprovação atual ou claim dependente da semântica ausente. Um protocolo superado legível pode ser interpretado pelo leitor histórico; reprodução só existe quando comando, referências e produtor históricos exatos continuam disponíveis.

Esta distinção emenda a regra ampla da [ADR 0022](0022-protocolo-versionado-do-resultado-de-execucao.md) que agrupava resultados antigos não conformes ao schema novo sob `superseded_seal`: a partir desta decisão, não conformidade com o contrato corrente não basta para escolher esse estado. O leitor classifica separadamente protocolo superado legível, selo superado, registro opaco, fato supersedido e falha de integridade. Também fica substituída a afirmação anterior do glossário de que todo selo superado continuaria reproduzível pelo caminho normal.

### 2. Leitores e proveniência são explícitos

Todo novo registro imutável relevante declara a proveniência necessária à sua interpretação: schema ou protocolo, contrato e hash, família de identidade, produtor e build, perfis e políticas aplicáveis e relações de supersessão. O registro de compatibilidade histórica seleciona leitores por essa identidade comprovada; não tenta parsers sucessivamente até algum aceitar.

Leitores históricos permanecem enquanto existirem registros ou formatos suportados que dependam deles. Eles podem sair do caminho operacional para um leitor arquivístico isolado e testado, mas não são retirados por prazo arbitrário. Legados sem discriminadores suficientes usam manifesto de compatibilidade e estado de legibilidade; suas linhas não recebem precisão retroativa inventada.

### 3. HTTP e intercâmbio preservam o comportamento observável

As operações existentes em `/api/v1` conservam método, caminho, parâmetros, schemas, status, erros, headers, autenticação, autorização, CORS, multipart, paginação, ordenação, idempotência e visibilidade pública. Publicar frontend e servidor juntos não torna aceitável uma ruptura silenciosa. Mudança incompatível exige operação ou versão nova e depreciação explícita.

O documento Swagger gerado pelo NestJS não se torna autoridade apenas por ser capturado. Antes do primeiro corte de cada superfície, seu comportamento executável e seus testes de contrato são reconciliados com um snapshot OpenAPI 3.1. Somente o snapshot aprovado, referenciando os JSON Schemas canônicos definidos pela decisão de contratos, torna-se autoridade daquele corte.

Representações observáveis permanecem exatas: tipo JSON, escala e precisão decimal, timezone e precisão temporal, `null` versus omissão, caixa de enums, Unicode, nomes de arquivo, content type, headers e ordenações. Conveniências idiomáticas do Rust não alteram contrato.

Imports e exports usam formatos versionados. Quando o conteúdo admite manifesto, ele é autocontido; um legado sem versão só pode ser identificado por assinatura determinística documentada. Ambiguidade é recusada, nunca resolvida por tentativa de parsers. Registros persistidos continuam legíveis, mas contratos de escrita e formatos externos podem seguir suporte e depreciação explícitos. Artefatos já armazenados preservam bytes e hashes; uma exportação regenerada promete equivalência do contrato, não identidade de bytes com um arquivo que não foi armazenado.

### 4. O migrador Rust continua a linhagem AIMOB

O `aimob-migrate` preserva o manifesto, a numeração, o ledger privado `aimob_internal.schema_migrations`, os checksums, as instalações `applied` e `baseline`, a lacuna deliberada da versão 036 e as baselines reconhecidas pelo migrador atual. Ele não substitui essa história por um ledger independente do SQLx.

Migrações aplicadas são imutáveis. A exceção já conhecida da migração 026 permanece um mapeamento explícito entre o checksum superado e o emendado. Qualquer exceção futura exige justificativa, equivalência demonstrada e teste de upgrade; nenhuma outra divergência de checksum é tolerada.

Mudanças seguem `expand -> backfill -> contract`:

1. expandem o schema sem quebrar leitores ou escritores ainda elegíveis;
2. executam backfills comprováveis e reconciliados;
3. contraem somente depois que nenhum runtime, leitor ou destino de retorno depende da forma anterior.

Rollback cotidiano troca o executável contra o schema ainda compatível; não depende de `down migration` destrutiva. Restore e recuperação point-in-time permanecem contingências operacionais separadas.

### 5. A escrita possui uma única autoridade

Cada vertical possui um único runtime autorizado a produzir novos fatos oficiais em um instante. Enquanto NestJS/Python ainda puderem reassumir a escrita, Rust respeita o piso de escrita mutuamente legível. Shadow grava apenas evidência paralela sob identidade e namespace próprios; não reutiliza IDs, chaves de idempotência ou referências oficiais.

A troca de autoridade é explícita e durável: um registro persistido de autoridade e epoch funciona como fence para a vertical. Todo caminho de mutação confere atomicamente esse fence dentro da mesma transação que grava o fato e recusa autoridade ou epoch obsoletos. O runtime anterior deixa de aceitar novas mutações, drena o trabalho em curso e só então o seguinte assume. Um rollback avança o fence para devolver a autoridade depois de nova drenagem e somente se os dados já gravados permanecerem compatíveis. Dois runtimes nunca escrevem simultaneamente a mesma vertical por suposta segurança de dual write.

Identificadores, chaves de idempotência e referências dos fatos existentes permanecem. Requisições autoritativas equivalentes preservam também as identidades e chaves que o contrato define deterministicamente; trocar o runtime não cria outro fato para a mesma intenção. O runtime Rust não recria entidades para depois relacioná-las por tabela de equivalência.

### 6. Canonicalizações, hashes e auditoria são famílias históricas

Rust reproduz exatamente cada família necessária à história, incluindo `canonicalizeUtf16`, `canonicalizeUtf8Ordinal`, as composições de identidade e o algoritmo legado de `packages/contracts/src/hash.ts`. Nesse algoritmo, cada unidade de código UTF-16 obtida por `charCodeAt(i)` contribui apenas com `charCodeAt(i) & 0xff`, e o comprimento usado no padding é `string.length`; isso não é UTF-8 nem uma declaração genérica de Latin-1. A migração não padroniza silenciosamente esses registros em SHA-256 sobre UTF-8.

Vetores canônicos cross-runtime cobrem ASCII, caracteres acentuados, pontos de código fora do BMP, pares substitutos válidos e surrogates isolados, além de números e composições de fronteira de cada consumidor. Uma família nova recebe identificador e versão novos e produz somente identidades novas. A cadeia de auditoria continua a partir do último elo verificável sob a família correspondente. Se uma troca de família for necessária, uma ponte explícita referencia a cabeça antiga e o primeiro elo novo de maneira verificável; não se cria outro evento gênese nem se afirma que famílias diferentes produzem o mesmo selo.

### 7. Reprodução de runtime aposentado é arquivística

Rust nunca se apresenta como a versão Python que produziu uma execução histórica, ainda que seus números sejam equivalentes. Quando a reprodução exata depender do produtor antigo, uma cápsula arquivística endereçada por conteúdo preserva binário ou imagem, locks, SBOM, plataforma, comando, dependências e smoke offline. Ela executa isolada, sem rede ou credenciais produtivas.

A cápsula permanece sob custódia enquanto houver registro cuja obrigação de reprodução dependa dela. Vulnerabilidade descoberta aumenta o isolamento, mas não altera os bytes identificados pela evidência. Se a cápsula deixar de executar, o registro continua histórico e a reprodução passa a ser declarada indisponível; nenhum runtime atual mascara essa limitação.

### 8. Artefatos preservam bytes, hashes e autoridade

DOCX, PDF/A e demais objetos históricos preservam os bytes e hashes originais. Relocação exige cópia byte a byte verificada e um mapa auditável entre referências; ela não reescreve a identidade histórica. Objeto ausente ou com hash divergente é indisponibilidade ou incidente de integridade, nunca sinal para regenerar e ocupar a referência antiga.

Regeneração, quando autorizada, cria outro artefato e uma relação explícita de supersessão. A fronteira concreta de montagem, conversão e validação documental permanece na decisão documental própria; esta ADR fixa apenas a preservação histórica.

### 9. Cada corte produz prova pré e pós-migração

Antes e depois de cada corte, um manifesto imutável e endereçado por conteúdo registra, conforme o escopo:

- schema, manifesto e ledger de migrações;
- contagens por tabela e estado, chaves e vínculos referenciais;
- verificações de registros imutáveis, famílias de hash e cadeias de auditoria;
- RLS, papéis e isolamento tenant-scoped;
- referências, existência e hashes de objetos;
- corpus histórico exercitado e divergências classificadas.

Fixtures sintéticas e sanitizadas permanecem versionadas no repositório. Dados reais necessários para verificar bytes e hashes formam corpus criptografado, controlado e fora do Git, sem payloads em logs ou bundles públicos. Descoberta e listagem podem expor o estado de legibilidade. Operações tipadas sobre registro opaco recusam com código e envelope de erro estáveis, em vez de devolver resposta parcial ou erro interno genérico. Conteúdo bruto exige capacidade arquivística específica e tenant-scoped. Falha de integridade continua fail-closed e gera incidente sem vazar o payload.

### 10. Preservação da migração não inventa retenção eterna

Esta migração não altera a política vigente de retenção ou eliminação autorizada. Uma eliminação legítima segue fluxo separado, explícito e auditável, para não parecer corrupção, rehash ou desaparecimento causado pela migração. A definição jurídica e institucional dessa política não é feita nesta ADR.

## Alternativas recusadas

- **Normalizar e rehashar todo o histórico para o formato Rust:** apaga a identidade e transforma registros antigos em fatos que nunca existiram.
- **Inferir versões por tentativa de parser:** parsers permissivos podem aceitar conteúdo sob semântica errada.
- **Nova baseline e novo ledger Rust:** rompe a prova de quais migrações realmente produziram o banco existente.
- **Dual write entre runtimes:** cria duas autoridades e torna divergência transacional difícil de reparar.
- **Down migrations destrutivas como rollback:** removem dados que o runtime novo pode já ter produzido.
- **Regenerar artefato ausente na referência antiga:** substitui evidência por bytes de outro produtor.
- **Usar o Rust como se fosse uma versão Python aposentada:** falsifica proveniência mesmo quando os resultados coincidem.
- **Tratar todo legado como corrupção ou todo hash divergente como legado:** confunde limitação histórica com incidente de integridade.

## Consequências

- A migração precisa manter temporariamente leitores, contratos e schemas anteriores mesmo depois de sua autoridade de escrita terminar.
- A retirada de NestJS e Python do servidor não elimina imediatamente a custódia de cápsulas arquivísticas necessárias à reprodução.
- O primeiro corte HTTP depende de congelar uma OpenAPI 3.1 reconciliada com o comportamento atual.
- Cada slice precisa declarar o piso de escrita, as famílias históricas alcançadas, o corpus exercitado e o manifesto de preservação.
- Mudanças incompatíveis, contração de schema, retirada de leitor e eliminação de cápsula tornam-se decisões verificáveis, não limpeza oportunista.
- Esta decisão não implementa a migração, não promove Rust, não define a fronteira documental dos adapters e não substitui os gates locais e o protocolo de promoção das ADRs [0033](0033-protocolo-de-equivalencia-e-promocao-do-motor-rust.md) e [0034](0034-topologia-de-execucao-e-isolamento-dos-executaveis-rust.md).
