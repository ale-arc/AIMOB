# Campanha inicial de referências de inferência — #613

Base: `72dca0f7`. Política e corpus versão `1.0.0`. Esta campanha qualifica um recorte computacional do runtime Rust/Supabase reconstruído pela ADR 0040; não constitui homologação profissional ou aprovação normativa.

## Execução

Com a instalação local previamente iniciada e autenticável:

```powershell
bun run test:reference
```

O comando reexecuta o compilador público de casos e `Command::decode/execute`, cria uma organização de teste e casos novos pela API, enfileira os mesmos métodos e consulta os resultados do worker real. Não apaga casos, volumes ou resultados anteriores. Não gera laudo nem decisão profissional. Credenciais são lidas de `.env.local`, sem criação automática ou inclusão na evidência; a URL deve ser local.

Em worktrees, pode-se indicar o arquivo de configuração da instalação existente:

```powershell
bun run test:reference --env-file C:/caminho/AIMOB/.env.local
```

O manifesto é escrito em `output/reference-campaign/<UUID>/manifest.json`. `--output <diretório>` fixa a localização, mas recusa sobrescrever um manifesto. `--local-only` limita a execução ao compilador/motor; seu manifesto registra esse modo e não comprova fila/API. Ausência de runtime, erro de domínio inesperado, divergência numérica, identidade ou estado diferente produzem saída não zero. O teste local da campanha integra `bun run test`; a prova integrada exige o comando próprio.

## Referências e precisão

- [Amostra de referência](../../test/fixtures/amostra-referencia-30.json): 30 registros; exclusões 7 e 16; 28 usados; resultados capturados de um programa de referência. O arquivo de origem permanece intacto e seu SHA-256 é fixado pela política.
- [Política de tolerâncias](../../test/reference/linear-policy.v1.json): igualdade exata para IDs, contagens, estados, razões e configuração. Tolerâncias absolutas: coeficientes, estatísticas, probabilidades e vetores `1e-7`; somas ANOVA e valores monetários completos `1e-5`; moeda/F exibidos `0,0051`; R² exibido `5,1e-8`. Nenhuma tolerância foi ampliada para aceitar uma divergência.
- [Oráculos independentes](../../test/reference/independent.v1.json): OLS/intervalos e covariâncias, com SHA-256 fixado na política. [Derivação offline](../../test/reference/derive-oracle.py) usa NumPy `lstsq`, matrizes racionais `Fraction` e integração da densidade Student por Gauss–Legendre de 256 nós e bisseção. Esse script opcional não é servidor, dependência da campanha ou gerador de resultados a partir do AIMOB.

A densidade e a definição da covariância têm referências primárias: [Student t, SciPy](https://docs.scipy.org/doc/scipy/reference/generated/scipy.stats.t.html) e [HC3, Statsmodels](https://www.statsmodels.org/stable/generated/statsmodels.regression.linear_model.RegressionResults.HC3_se.html). Fórmulas/valores são calculados independentemente; não chamam funções estatísticas do motor. O caso Student com df=4 também possui [derivação analítica do quantil](../research/2026-10-03-regression-rebuild-evidence.md).

## Cobertura inicial

| Caso | Prova |
|---|---|
| `reference-original` | Configuração, IDs, coeficientes, t/p, ANOVA, ajustados/resíduos por ID, ponto e IC80. Auxiliar explícita `topografia_inv2=1/topografia²`, mantendo o código original. Predição vem do oráculo matemático, pois não foi capturada no programa de referência. |
| `reference-native` | `sqrt(Y) ~ sqrt(area) + inverse(topografia) + square(localizacao)`, ponto R$ 175.548,33 e IC80 R$ 157.911,88–194.118,21. R²/F na precisão visível do programa de referência; coeficientes, t/p, ANOVA, vetores e predição pelo oráculo independente. |
| `worked-student` | x=0…5, y=[2,2,5,7,8,12]. beta=[1,2], SSE=4, df=4, F=70, R²=35/37. Dois avaliandos, t/p, IC de coeficientes/média e predição distintos. |
| `worked-hc` | x=1…5, y=[2,4,5,4,5]. beta=[2,2;0,6], SSE=2,4, df=3. Quatro matrizes HC0–HC3 e inferência declarada Student-t/df=3; IC clássico separado. |
| `worked-search` | x=[1,4,9,16,25,36], y=[5,3;7,7;11;14;16,7;20,3]. Em u=sqrt(x), y=2+3u+0,3[1,-1,0,0,-1,1]; resíduos ortogonais ao intercepto/u, SSE=0,36, F=1750. Busca de quatro transformações, orçamento 100, raiz em primeiro lugar. Mantém Y identidade e AICc na mesma escala; não qualifica busca multiescala. |
| `perfect-fit` | Estimativas finitas; F/p indisponíveis e motivos exatos, HC0–HC3 explicitamente não executados. |
| `constant-y`, `inverse-zero`, `singular`, `duplicate-id` | Estados/erros exatos; repetição de ID recusada antes da fila; demais falhas terminais no motor/worker. |
| Três variantes da amostra de referência | Inclusão das duas linhas excluídas, confiança 95% e troca de IDs geram identidades diferentes. 30 registros considerados produzem estimativa distinta. |

Há 13 casos. Os testes negativos do comando perturbam a moeda além da tolerância e trocam um ID mantendo os valores; ambos devem falhar. Indisponibilidade da API também deve falhar, sem substituir a prova integrada por execução offline.

O manifesto identifica política/corpus, referências, arquivos de motor/contratos/perfil, adaptador, scripts, versões e hashes por configuração/caso. Na integração, o hash de entrada e o hash do documento devem ser iguais aos da compilação local. A leitura HTTP reconhece o resultado e valida seu hash selado; uma segunda leitura conserva status, hash do resultado e snapshot. A comparação diferencial de todos os campos de resultado usa a tolerância de vetores para números e igualdade exata para estrutura, textos, estados, IDs e contagens. Essa comparação é evidência de transporte e execução, separada dos valores esperados dos oráculos científicos.

Diferenças de `libm` entre Windows e Linux podem mudar últimas casas da inferência robusta e o hash do resultado. Cada execução conserva seu próprio hash exato; não exigimos um único hash binário entre plataformas e não substituímos os hashes persistidos. No caso de 30 linhas, a maior diferença observada nos intervalos robustos foi `5,684341886080802e-14`, abaixo de `1e-7`.

## Falha detectada e correção

Antes da correção, a integração do caso Student falhou com HTTP 422: “O resultado não corresponde ao hash da execução.” Resíduos arredondados geravam `-0.0`; PostgreSQL JSONB devolvia `0.0`. A normalização de zero após o arredondamento da regressão sela novos resultados com a representação persistível. O teste público `new_regression_results_do_not_lose_their_hash_when_jsonb_removes_signed_zero` reproduz a perda de sinal e compara os hashes. Não altera o protocolo canônico, reconhecedor, dados ou hashes previamente selados.

## Limites

Elasticidade do programa de referência versus derivada local AIMOB, equivalência geral de média/moda/mediana após retransformação, diagnósticos completos, grau normativo e homologação continuam não qualificados, pelos motivos registrados na política e no relatório original. O programa de referência não forneceu coeficientes/vetores completos do segundo ajuste nem intervalo de predição; nesses campos a referência é independente, sem alegação de equivalência do estimando desse programa. A busca não publica intercepto entre seus coeficientes e esta campanha não afirma validá-lo nessa saída.

O mapa #612 deve ampliar essa matriz em cada ticket científico; repetir a campanha completa antes do aceite final. Não há gatilhos ou execução no GitHub Actions.

## Validação executada em 2026-10-03

[Evidência compacta, hashes e resultados](evidence/reference-campaign-613-2026-10-03.json). A campanha final do commit de implementação `5f37f5a` passou em 13 casos locais (841 verificações) e nos mesmos 13 casos pela API/worker reais (907 verificações, além das comparações completas de transporte). Manifesto completo local: `output/reference-campaign-613-final/manifest.json`; imagens API/worker e hash desse manifesto estão na evidência.

`bun run test`, `bun run typecheck`, `bun run lint` e `bun run build` terminaram com código zero. A suíte completa executou 52 testes Rust, 301 de contratos, 503 web e os oito testes então existentes da campanha. Após os ajustes da revisão, os nove testes da campanha e ESLint dos scripts foram repetidos e passaram. Os logs estão em `output/gates-613/`, com seus hashes registrados. O build emitiu o aviso de bundles web maiores que 500 kB.

## Standards

Revisão paralela sobre `git diff 72dca0f7...HEAD`: nenhuma violação documentada de domínio, ADR 0040, preservação de dados ou proibição de Actions. Dois julgamentos de manutenção: execução/leitura do comando repetidas no harness; reserva do manifesto tardia, permitindo criar casos antes de recusar destino ocupado. Ambos corrigidos em `5f37f5a` e confirmados por nova leitura independente: helper `runCampaign` e reserva atômica por `openSync('wx')` antes da execução/API. Nenhum achado restante.

## Spec

Um achado P1 no HEAD inicial: a conversão CRLF/LF fazia o hash pré-registrado diferir do blob publicado, bloqueando a reprodução em novo checkout. A derivação agora grava LF explicitamente; arquivo, blob e política compartilham `7ac121980e9557e9f92ac452f874a164b3f5ca35454435d718568635909cc3f4`. O teste público reproduz o corpus LF; a revisão independente confirmou o fechamento no HEAD `5f37f5a`. Nenhuma outra lacuna material, scope creep ou erro de implementação foi identificado.

Revisão final: Standards — 2 julgamentos corrigidos, 0 violações/pendências; Spec — 1 achado P1 corrigido, 0 pendências. Nenhum problema restante em ambos os eixos.
