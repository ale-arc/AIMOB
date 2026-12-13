# ADR 0033: protocolo de equivalência e promoção do motor Rust

- Status: Accepted; estratégia de migração incremental substituída pela [ADR 0040](0040-reconstrucao-rust-supabase.md)
- Data: 2026-08-30
- Escopo: método comparativo direto por inferência estatística, qualificação do motor Rust e transição da autoridade Python-Rust

## Contexto

A ADR 0032 tornou Rust o runtime-alvo do backend e do motor, condicionando qualquer substituição à paridade comprovada. A pilha numérica escolhida combina `faer`, `statrs` e semântica estatística própria do AIMOB; ela não promete igualdade bit a bit entre plataformas. O protótipo do seam demonstrou que o Rust consegue verificar o comando canônico, executar um núcleo sem efeitos e comparar resultados sem assumir autoridade, mas não definiu o que conta como equivalência nem quais evidências permitem promoção.

O motor Python atual é uma referência diferencial útil, não um oráculo independente. Usar sua saída como verdade única copiaria defeitos e faria duas implementações concordantes parecerem corretas. Exigir identidade binária de todos os números, por outro lado, confundiria variação legítima de ponto flutuante com erro. A decisão foi confirmada em sessão HITL de wayfinding em [Definir o protocolo de equivalência e promoção do motor Rust](https://github.com/ale-arc/aimob-privado/issues/427).

## Decisão

### 1. A qualificação pertence a um escopo fechado

O veredito aplica-se somente à combinação selada de:

```text
build e hash do motor
+ método e versão
+ schemas de comando e resultado
+ contrato do método
+ perfil normativo e política estatística
+ plataforma e backend numérico
+ modo de paralelismo
+ política de tolerância
+ corpora de calibração e qualificação
```

Cada target, backend e modo de paralelismo possui manifestação própria. Qualificar uma combinação não qualifica outra por herança. Somente uma combinação qualificada pode tornar-se autoritativa no ambiente em que executará.

### 2. A equivalência é estratificada

Exigem igualdade exata:

- schemas, versões, identidades, referências, hashes e bytes canônicos;
- presença ou ausência de campos, `null` e razão de indisponibilidade;
- ordem de linhas, variáveis, avaliandos e candidatos;
- contagens, posto, graus de liberdade e conjuntos aceitos;
- códigos e estágios de falha;
- transformações, enums, estados e diagnósticos emitidos;
- alertas, classificações, graus, aplicabilidade e resultado de aceitação ou rejeição;
- modelo selecionado, identidade e hash do candidato;
- repetibilidade canônica dentro do mesmo escopo qualificado.

Admitem tolerância pré-registrada por família:

- coeficientes, intercepto, valores ajustados e resíduos;
- somas de quadrados, variâncias, covariâncias e erros-padrão;
- estatísticas t/F, p-valores, quantis e funções de distribuição;
- correlações, correlações parciais, VIF e matrizes numéricas;
- estatísticas de normalidade, Breusch-Pagan, White e Durbin-Watson;
- Cook, DFFITS, DFBETAS e resíduos studentizados;
- AICc, pesos e métricas contínuas de busca;
- projeções, elasticidades, intervalos e valores contínuos de gráficos e estatística descritiva.

Valores não finitos em campos garantidos são falha. Zero nunca representa indisponibilidade. A ausência contingente continua sendo `null` acompanhada de uma razão exata de `numeric_availability`.

Se valores numericamente toleráveis produzirem classificações, alertas, seleções ou graus diferentes, o comparador registra `decision_boundary_conflict` e bloqueia a promoção. Esse marcador pertence à evidência de qualificação; não cria um estado novo no resultado produtivo.

### 3. As tolerâncias são calibradas antes da qualificação

A comparação de cada família usa:

```text
|esperado - obtido|
  <= max(tolerância_absoluta,
         tolerância_relativa * max(|esperado|, |obtido|))
```

A política é versionada por família, com exceções explícitas por campo quando a evidência as justificar. Os valores vigentes `absoluteTolerance = 1e-8` e `relativeTolerance = 1e-9` são ponto de partida da calibração, não autorização automática para todas as grandezas.

O processo separa:

1. corpus independente de calibração, usado para propor as tolerâncias;
2. revisão e congelamento da política;
3. corpus holdout de qualificação, casos adversariais e casos de fronteira, executados sem alterar a régua.

O corpus de calibração não pode ser o único conjunto usado para aprovar. Alterar a política depois de observar o candidato cria uma nova versão e reinicia a qualificação integral.

### 4. A cobertura encerra por obrigações, não por contagem

A matriz de cobertura deve ligar a uma evidência independente ou invariante forte:

- cada família pública de resultado;
- cada transformação em cenário válido, no limite e inválido;
- cada diagnóstico em condição normal, alerta e indisponível quando matematicamente possível;
- cada falha, com código e estágio exatos;
- matrizes de posto completo, quase singular e deficiente, alavancagem unitária e variância residual nula;
- vetores abaixo, exatamente no limite e acima de cada limiar decisório;
- busca com orçamento, empates, quase empates, ordenação, contadores e hashes;
- ao menos um corpus real anonimizado por tipologia declarada, usado como referência diferencial.

Os casos dourados e invariantes existentes são sementes. Não constituem, por sua contagem, cobertura suficiente.

### 5. A evidência possui uma hierarquia explícita

A ordem é:

1. fórmula fechada, especificação ou referência independente;
2. invariantes e propriedades metamórficas;
3. corpus real anonimizado e revisado;
4. comparação diferencial com o Python congelado.

O Python revela divergências, mas não decide sozinho quem está correto. Não há dispensa para obrigação do contrato. Uma divergência só se resolve por correção verificável do Rust, correção da referência sustentada por evidência independente ou nova versão explícita de contrato ou política seguida de qualificação integral.

### 6. Qualificação e autoridade são gates distintos

| Estágio | Poder |
| --- | --- |
| `shadow` | Executa comandos espelhados e grava evidência comparativa; não influencia resultado, decisão, laudo ou estado autoritativo. |
| `qualified` | O escopo passou pela validação computacional independente e está elegível para release; continua sem autoridade. |
| `authoritative` | Uma decisão institucional explícita de release ativa o Rust como único produtor oficial daquele escopo. |
| Runtime anterior | Pode permanecer como rollback declarado até a retirada; nunca opera como segunda autoridade nem fallback silencioso por requisição. |

Os papéis mínimos são separados:

1. implementador do candidato;
2. validador computacional independente;
3. profissional habilitado que valida a semântica do método no escopo;
4. autoridade institucional que decide o release.

Nenhuma pessoa pode ser a única responsável por implementar, validar e autorizar toda a cadeia. Ausência de responsável exigido mantém o escopo não qualificado ou sem release; a plataforma não fabrica aprovação.

### 7. Mudança material suspende a autoridade

Mudança em build, dependência, algoritmo, plataforma, backend, paralelismo, schema, contrato, perfil, política, tolerância ou corpus cria um novo escopo. A descoberta de defeito crítico também suspende novas execuções autoritativas do escopo afetado. O bundle e o veredito anteriores permanecem históricos; retomar a autoridade exige análise de impacto e nova qualificação aplicável.

### 8. O veredito é preservado em bundle imutável

O bundle de qualificação, endereçado por conteúdo, contém:

- manifesto completo do escopo;
- commits, build, target, backend, dependências e ferramentas;
- hashes de schemas, contratos, perfis, políticas, corpora e tolerâncias;
- matriz de cobertura preenchida;
- entradas e saídas canônicas anonimizadas;
- comparação campo a campo, erros absolutos e relativos e conflitos decisórios;
- falhas, indisponibilidades, diagnósticos e divergências resolvidas;
- comandos de reprodução;
- identidades, pareceres e assinaturas dos responsáveis.

Um resumo de aprovado ou logs de shadow isolados não substituem esse pacote.

## Alternativas consideradas e recusadas

- **Igualdade bit a bit de todos os números:** não é portável entre plataformas e backends e confundiria variação legítima com erro.
- **Equivalência somente da decisão final:** esconderia defeitos em estatísticas, diagnósticos e evidências que sustentam a decisão profissional.
- **Python como oráculo único:** preservaria seus defeitos e não detectaria erro comum às duas implementações.
- **Tolerância global ajustada até os testes passarem:** seria aprovação retrospectiva e permitiria que grandezas de natureza diferente compartilhassem uma régua inadequada.
- **Quantidade fixa de casos ou cobertura de linhas:** não demonstra que famílias, limiares e falhas relevantes foram exercitados.
- **Dispensa humana de divergência:** substitui evidência por exceção informal e torna o veredito irreproduzível.
- **Promoção automática após testes:** confunde qualificação computacional, validação profissional e release institucional.
- **Duas autoridades ou fallback silencioso:** impede saber qual motor produziu um resultado e mascara incidentes durante a migração.

## Consequências

- O Rust pode divergir numericamente dentro de uma política comprovada, mas nunca divergir silenciosamente em identidade, estado, decisão ou evidência.
- A qualificação torna-se mais custosa que uma suíte diferencial, pois exige corpora independentes, matriz completa, segregação de papéis e bundle reproduzível.
- Corrigir um defeito comprovado do Python é permitido, desde que a mudança seja explícita, versionada e requalificada; paridade não obriga copiar erro.
- A ativação autoritativa depende também dos gates locais/operacionais e do plano de shadow, rollback e retirada decididos em tickets próprios do mapa de migração.
- Esta ADR não define duração ou volume de shadow, critérios gerais de performance e segurança, convivência de dados históricos nem a ordem das ondas. Ela define exclusivamente equivalência e elegibilidade do motor para promoção.
