# Campanha inicial de referências de inferência — #613

Esta campanha qualifica um recorte computacional do motor; não constitui homologação profissional ou aprovação normativa. Começou na base `72dca0f7`, com política e corpus `1.0.0`, e as seções de cada ampliação dizem a versão da política que ela trouxe.

> As seções [Falha detectada e correção](#falha-detectada-e-correção), [Validação executada em 2026-10-03](#validação-executada-em-2026-10-03), [Standards](#standards) e [Spec](#spec) são registros daquela data, feitos na arquitetura que a [ADR 0042](../adr/0042-arquitetura-offline-tauri-sqlite.md) suspendeu. A prova por API e worker que elas citam não existe mais.

## Execução

A campanha roda inteira na máquina, sem serviço nem credencial, como pede a edição offline ([ADR 0042](../adr/0042-arquitetura-offline-tauri-sqlite.md)). Ela precisa do Bun e do Rust nas versões de `package.json` e `rust-toolchain.toml`, e do Git. Todos os comandos desta seção partem da raiz do repositório.

### Rodar a campanha

```powershell
cargo build --locked --workspace --example reference-command
bun run test:reference
```

O primeiro comando compila o executor, e só ele usa a rede, para baixar as dependências do Cargo que faltarem. O segundo também o compilaria, mas a campanha espera no máximo três minutos pelo executor, e uma compilação do zero pode passar disso.

O resultado sai numa linha, `Campanha passed: <caminho>` ou `Campanha failed: <caminho>`, com o caminho do manifesto. O código de saída é zero só quando tudo passou. Numa reprovação, o campo `error` do manifesto diz o motivo, e as verificações com `"passed": false` em `cases` e `relations` dizem o que divergiu.

| Opção | Efeito |
|---|---|
| `--output <diretório>` | Grava `manifest.json` nesse diretório, e não em `output/reference-campaign/<UUID>/`. Um manifesto que já existe não é sobrescrito: a campanha termina com erro. |
| `--policy <arquivo>` | Usa outra política no lugar de `test/reference/linear-policy.v1.json`. É como os testes negativos trocam oráculo e amostra. |

Opção desconhecida, repetida ou sem valor encerra o comando com código 1 e a nomeia na saída de erro, antes de calcular e sem criar manifesto.

### O que ela confere

1. **Selos.** A amostra e os três oráculos precisam ter o SHA-256 registrado na política. Se um divergir, nada é calculado.
2. **Casos.** O executor [`reference-command`](../../crates/aimob-core/examples/reference-command.rs) prepara e calcula cada caso pelas funções públicas do `aimob-core` e do `aimob-engine`. Cada campo previsto no caso é comparado com o valor esperado, dentro da tolerância da política ou por igualdade exata.
3. **Reexecução.** O comando de cada caso concluído é decodificado e calculado de novo, e o hash do resultado precisa ser o mesmo.
4. **Relações entre casos.** Mudar exclusões, confiança ou identificadores precisa mudar a identidade da execução; permutar as linhas do caso serial precisa preservar as estatísticas.

Ela não cria avaliação, não abre o banco do aplicativo e não gera laudo. O campo `mode` do manifesto vale sempre `local-only`.

`bun run rust:reference` roda os testes da campanha, com os casos negativos. Ele faz parte de `bun run test` e da trilha Rust do `verify:local` e da CI.

### Regenerar os oráculos

[`derive-oracle.py`](../../test/reference/derive-oracle.py) regrava `independent.v1.json`, `diagnostics.v1.json` e `serial.v1.json` em `test/reference/`, sem ler nenhuma saída do AIMOB. Os arquivos versionados se reproduzem byte a byte com Python 3.13 e as versões abaixo. Com outra versão do SciPy ou do statsmodels, o script para com erro, mas `independent.v1.json` já foi regravado a essa altura. A versão do NumPy ele não confere.

```powershell
py -3.13 -m venv .venv
.venv/Scripts/python -m pip install numpy==2.4.2 scipy==1.17.1 statsmodels==0.14.6
.venv/Scripts/python test/reference/derive-oracle.py
git diff --stat -- test/reference
```

Sem mudança no script, na amostra ou na política estatística, o `git diff` sai vazio. Uma diferença só nas últimas casas vem do ambiente numérico: descarte-a em vez de selar hash novo. O comparador em R do Breusch–Godfrey é opcional e está descrito [na sua seção](#breuschgodfrey-lm1-36).

### Atualizar o hash da política

Quando a mudança do oráculo é intencional, calcule o SHA-256 de cada arquivo:

```powershell
Get-FileHash test/reference/independent.v1.json, test/reference/diagnostics.v1.json, test/reference/serial.v1.json | ForEach-Object { "$($_.Hash.ToLower())  $(Split-Path $_.Path -Leaf)" }
```

Copie o valor, em minúsculas, para o campo correspondente de [`linear-policy.v1.json`](../../test/reference/linear-policy.v1.json) e rode a campanha de novo:

| Arquivo | Campo da política |
|---|---|
| `independent.v1.json` | `independentOracleSha256` |
| `diagnostics.v1.json` | `diagnosticOracleSha256` |
| `serial.v1.json` | `serialOracleSha256` |

A amostra `test/fixtures/amostra-referencia-30.json` é selada do mesmo modo, em `fixtureSha256`.

A política muda no lugar, sem arquivo novo, e a árvore de assurance não confere o conteúdo dela ([ADR 0054](../adr/0054-forma-canonica-da-arvore-de-assurance.md)). Dois campos estão presos a documentos selados: `version` e `serialOracleSha256` também constam de `protocols/urban-linear-diagnostics/1.1.0.json` e do contrato vigente em `assurance/contracts/direct_comparative_linear/`. Mudar um deles pede versão nova desses documentos; só trocar a política reprova nos testes do `aimob-engine`.

## Referências e precisão

- [Amostra de referência](../../test/fixtures/amostra-referencia-30.json): 30 registros; exclusões 7 e 16; 28 usados; resultados capturados de um programa de referência. O arquivo de origem permanece intacto e seu SHA-256 é fixado pela política.
- [Política de tolerâncias](../../test/reference/linear-policy.v1.json): igualdade exata para IDs, contagens, estados, razões e configuração. Tolerâncias absolutas: coeficientes, estatísticas, probabilidades e vetores `1e-7`; somas ANOVA e valores monetários completos `1e-5`; moeda/F exibidos `0,0051`; R² exibido `5,1e-8`. Nenhuma tolerância foi ampliada para aceitar uma divergência.
- [Oráculos independentes](../../test/reference/independent.v1.json): OLS/intervalos e covariâncias, com SHA-256 fixado na política. [Derivação offline](../../test/reference/derive-oracle.py) usa NumPy `lstsq`, matrizes racionais `Fraction` e integração da densidade Student por Gauss–Legendre de 256 nós e bisseção. Esse script opcional não é servidor, dependência da campanha ou gerador de resultados a partir do AIMOB.

- [Oráculo de diagnósticos](../../test/reference/diagnostics.v1.json) (#22): SHA-256 fixado na política em `diagnosticOracleSha256`; o mesmo [script](../../test/reference/derive-oracle.py) o deriva sem tocar nos bytes de `independent.v1.json`. Ver [Diagnósticos](#diagnósticos-22).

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
| `constant-y`, `inverse-zero`, `singular`, `duplicate-id` | Estados/erros exatos; repetição de ID recusada na preparação do comando; demais falhas terminais no motor. |
| Três variantes da amostra de referência | Inclusão das duas linhas excluídas, confiança 95% e troca de IDs geram identidades diferentes. 30 registros considerados produzem estimativa distinta. |

| `worked-diagnostics` | x=1…12, d=[0,1]×6, y=[5,3; 10,5; 9,8; 13,9; 13,2; 19,6; 15; 22,9; 18,6; 25,8; 27,9; 24,3]. Duas regressoras, n=12: normalidade executada, Wald robusto com q=2 e auxiliar White com square(d)=d, que precisa descartar um termo (posto 5 de 6 termos brutos). Só diagnósticos; ver abaixo. |
| `worked-outlier-tie` | x=2…9, y=[1,3,4,3,1,0,0,0]. `WORKED-1` tem \|r\| = 2 na aritmética exata e precisa sair como resíduo discrepante e como sugestão de saneamento, sob o operador `>=` publicado (#114). |

Há 18 casos (três seriais, da #36). Os testes negativos do comando perturbam a moeda além da tolerância e trocam um ID mantendo os valores; ambos devem falhar.

O manifesto identifica política/corpus, referências, arquivos de motor/contratos/perfil, adaptador, scripts, versões e hashes por configuração/caso.

Diferenças de `libm` entre Windows e Linux podem mudar últimas casas da inferência robusta e o hash do resultado. Cada execução conserva seu próprio hash exato; não exigimos um único hash binário entre plataformas e não substituímos os hashes persistidos. No caso de 30 linhas, a maior diferença observada nos intervalos robustos foi `5,684341886080802e-14`, abaixo de `1e-7`.

## Diagnósticos (#22)

Política `1.1.0`. Os diagnósticos publicados pelo motor passam a ser conferidos em cinco casos: `worked-student`, `worked-hc`, `worked-diagnostics`, `reference-original` e `reference-native`. As expectativas estão em `diagnostics.v1.json`, com a forma do resultado, e entram como verificações comuns do caso.

O oráculo vem de implementações de referência com versão fixada no script: SciPy 1.17.1 e statsmodels 0.14.6. Cada estatística é refeita em NumPy pela fórmula fechada publicada, e a derivação aborta se as duas não coincidirem em `1e-9`. Nenhuma saída do AIMOB é lida. Os limiares vêm de `assurance/policies/statistical-policy/1.2.0.json`, a política que o Documento compilado sela.

| Diagnóstico | Campo conferido | Referência | Tolerância |
|---|---|---|---|
| Normalidade D'Agostino–Pearson K² | `diagnostics.normality` (estatística, p, estado; `skipped` com n<8) | [`scipy.stats.normaltest`](https://docs.scipy.org/doc/scipy/reference/generated/scipy.stats.normaltest.html); D'Agostino (1971), Anscombe–Glynn (1983), D'Agostino–Belanger–D'Agostino (1990); p conferido contra `exp(-K²/2)` | `1e-7` |
| Breusch–Pagan studentizado (Koenker) | `diagnostics.homoscedasticity` e `tests.breusch_pagan` | [`het_breuschpagan(robust=True)`](https://www.statsmodels.org/v0.14.6/generated/statsmodels.stats.diagnostic.het_breuschpagan.html); nR² de e² sobre as regressoras | `1e-7` |
| White | `tests.white`: estatística, p, termos brutos, posto, gl, gl residual | [`het_white`](https://www.statsmodels.org/v0.14.6/generated/statsmodels.stats.diagnostic.het_white.html); White (1980); posto por `matrix_rank` | `1e-7`; posto e gl exatos |
| Wald F robusto HC0–HC3 | `robust_inference.estimators.HCk.jointTest`: F, W, p, gl | [`OLS(cov_type=HCk).f_test`](https://www.statsmodels.org/v0.14.6/generated/statsmodels.regression.linear_model.RegressionResults.f_test.html); W = (Rb)'(RVR')⁻¹Rb contra F(q, n−p) | `1e-7`; gl exatos |
| Durbin–Watson descritivo | `diagnostics.autocorrelation.statistic` e ordem por ajustado | [`durbin_watson`](https://www.statsmodels.org/v0.14.6/generated/statsmodels.stats.stattools.durbin_watson.html) sobre os resíduos ordenados por ajustado e ID | `1e-7`; ordem exata |
| Alavancagem, resíduos studentizados interno/externo, Cook, DFFITS | `observations[i]` | [`OLSInfluence`](https://www.statsmodels.org/v0.14.6/generated/statsmodels.stats.outliers_influence.OLSInfluence.html); Cook (1977), Belsley–Kuh–Welsch (1980) | `1e-7` |
| Resíduos discrepantes e pontos influentes | contagens, estado, ocorrências e limiar | política 1.2.0: \|r\| ≥ 2; Cook > 4/n | contagens exatas |
| VIF | `diagnostics.multicollinearity` | [`variance_inflation_factor`](https://www.statsmodels.org/v0.14.6/generated/statsmodels.stats.outliers_influence.variance_inflation_factor.html); Marquardt (1970) | `1e-7` |
| Faixas de normalidade, correlações isoladas e parciais, ajuste na escala de Y | `complementary_diagnostics` e `partial_correlation_matrix` | Pearson por `numpy.corrcoef`; parcial pela correlação dos resíduos após remover as demais variáveis, caminho distinto da inversa da matriz de correlações usada pelo motor | `1e-7`; desvio-padrão em R$ `1e-5`; contagens exatas |

Contagens comparadas exatamente não podem depender de arredondamento no limiar: a derivação recusa resíduo ou Cook a menos de `1e-6` do limite. A exceção é o resíduo com empate exato, provado sobre r² em aritmética racional (#114): em `worked-outlier-tie` o oráculo conta o elemento com |r| = 2, como manda a ADR 0053. Cook não tem essa exceção, porque o operador é estrito e sem tolerância, e o arredondamento decide o lado do empate ([#180](https://github.com/ale-arc/AIMOB/issues/180)). Nas faixas de normalidade vale a regra de empate declarada na [ADR 0053](../adr/0053-regra-de-empate-nos-limites-dos-diagnosticos.md) (#53): o resíduo padronizado no limite está dentro da faixa. Em `worked-student`, |e/s| = 1 coincide com a faixa de 68%; o oráculo conta esses resíduos dentro dela, e a contagem voltou a ser conferida.

Resultado na #22: a campanha local passou em 14 casos e 1.868 verificações, das quais 933 são de diagnóstico. **Nenhuma divergência do motor foi encontrada**, e o motor não mudou. Os testes negativos novos provam duas coisas: um oráculo alterado sem novo hash recusa a campanha, e uma estatística White perturbada em `1e-6`, com hash atualizado, falha exatamente nessa verificação.

## Breusch–Godfrey LM(1) (#36)

Política `1.2.0`. O BG LM(1) passa a ter oráculo próprio, `serial.v1.json`, selado por `serialOracleSha256`. O protocolo foi fixado antes da comparação com o motor: uma defasagem, resíduos defasados preenchidos com zero (a auxiliar mantém as n linhas), LM = n·R² da auxiliar, referência qui-quadrado com 1 grau de liberdade, alpha serial da política 1.2.0 (`serialSignificanceLevel`) e tolerâncias `1e-7` para estatística e valor-p. A ordem é a chave serial declarada; a amostra lista os elementos fora dessa ordem, e o motor precisa reconstruí-la pelos identificadores.

Comparadores: [`acorr_breusch_godfrey(nlags=1)`](https://www.statsmodels.org/v0.14.6/_modules/statsmodels/stats/diagnostic.html) do statsmodels 0.14.6, executado; e o algoritmo publicado de [`lmtest::bgtest(order = 1, fill = 0)`](https://search.r-project.org/CRAN/refmans/lmtest/html/bgtest.html) (auxiliar de e sobre [X, e defasado com 0], LM = n·Σŷ²/Σe²), refeito em NumPy. A derivação aborta se os dois divergirem além de `1e-9`. `derive-bgtest.R` roda o próprio pacote R (lmtest 0.9-40) sobre as mesmas entradas e grava `serial-lmtest.v1.json`; quando esse arquivo existe, `derive-oracle.py` recusa divergência além de `1e-7`.

| Caso | Dados | Leitura esperada |
|---|---|---|
| `worked-serial` | x=1…12 na ordem serial, y=[5,1; 6,9; 9,6; 11,2; 11; 12,1; 14,9; 17,2; 17,8; 18,3; 21,5; 24,6]; linhas listadas fora de ordem | LM≈0,5587, p≈0,4548: não rejeita |
| `worked-serial-permuted` | o mesmo, com linhas e identificadores permutados em conjunto | igual a `worked-serial` dentro da tolerância |
| `worked-serial-diagnostics` | dados de `worked-diagnostics` (x, d) na ordem de x | LM≈6,4398, p≈0,0112: rejeita |

Cada caso confere estatística, valor-p, posto e graus de liberdade da auxiliar, decisão contra o alpha, ordem serial e o DW descritivo na mesma ordem. As relações exigem que a permutação conjunta preserve o BG e o DW, e que os identificadores de entrada difiram. Em `worked-diagnostics`, sem escopo serial declarado, o BG continua sem estatística nem valor-p, com o motivo.

Com o oráculo conferido, o contrato `urban-linear-diagnostics@1.1.0` publica o BG como teste inferencial qualificado no escopo serial admitido ([ADR 0052](../adr/0052-breusch-godfrey-qualificado-pela-campanha-de-referencia.md)). Resultados selados pelo 1.0.0 continuam com o candidato.

## Falha detectada e correção

Antes da correção, a integração do caso Student falhou com HTTP 422: “O resultado não corresponde ao hash da execução.” Resíduos arredondados geravam `-0.0`; PostgreSQL JSONB devolvia `0.0`. A normalização de zero após o arredondamento da regressão sela novos resultados com a representação persistível. O teste público `new_regression_results_do_not_lose_their_hash_when_jsonb_removes_signed_zero` reproduz a perda de sinal e compara os hashes. Não altera o protocolo canônico, reconhecedor, dados ou hashes previamente selados.

## Limites

Continuam não qualificados, pelos motivos registrados na política e no relatório original:

- elasticidade do programa de referência versus a derivada local do AIMOB;
- equivalência geral de média, moda e mediana após retransformação;
- qualquer leitura inferencial de autocorrelação fora do Breusch–Godfrey LM(1) em escopo serial admitido (mais de uma defasagem, ordem pelos ajustados, ordem inferida da importação);
- valor-p do Durbin–Watson, que o motor não calcula: só a estatística descritiva é conferida;
- guarda numérica (`numerical_stability.reciprocal_condition`), séries gráficas e sugestões de saneamento, que não são estatísticas de diagnóstico com oráculo; das sugestões, só `worked-outlier-tie` confere operador, limiar e elementos, no empate exato;
- grau normativo e homologação.

Os diagnósticos qualificados acima são equivalência computacional com as referências citadas. Não promovem nenhum campo `qualification` do resultado nem alteram a política de diagnósticos obrigatórios. O programa de referência não forneceu coeficientes/vetores completos do segundo ajuste nem intervalo de predição; nesses campos a referência é independente, sem alegação de equivalência do estimando desse programa. A busca não publica intercepto entre seus coeficientes e esta campanha não afirma validá-lo nessa saída.

O mapa #612 deve ampliar essa matriz em cada ticket científico; repetir a campanha completa antes do aceite final.

## Validação executada em 2026-10-03

[Evidência compacta, hashes e resultados](evidence/reference-campaign-613-2026-10-03.json). A campanha final do commit de implementação `5f37f5a` passou em 13 casos locais (841 verificações) e nos mesmos 13 casos pela API/worker reais (907 verificações, além das comparações completas de transporte). Manifesto completo local: `output/reference-campaign-613-final/manifest.json`; imagens API/worker e hash desse manifesto estão na evidência.

`bun run test`, `bun run typecheck`, `bun run lint` e `bun run build` terminaram com código zero. A suíte completa executou 52 testes Rust, 301 de contratos, 503 web e os oito testes então existentes da campanha. Após os ajustes da revisão, os nove testes da campanha e ESLint dos scripts foram repetidos e passaram. Os logs estão em `output/gates-613/`, com seus hashes registrados. O build emitiu o aviso de bundles web maiores que 500 kB.

## Standards

Revisão paralela sobre `git diff 72dca0f7...HEAD`: nenhuma violação documentada de domínio, ADR 0040, preservação de dados ou proibição de Actions. Dois julgamentos de manutenção: execução/leitura do comando repetidas no harness; reserva do manifesto tardia, permitindo criar casos antes de recusar destino ocupado. Ambos corrigidos em `5f37f5a` e confirmados por nova leitura independente: helper `runCampaign` e reserva atômica por `openSync('wx')` antes da execução/API. Nenhum achado restante.

## Spec

Um achado P1 no HEAD inicial: a conversão CRLF/LF fazia o hash pré-registrado diferir do blob publicado, bloqueando a reprodução em novo checkout. A derivação agora grava LF explicitamente; arquivo, blob e política compartilham `7ac121980e9557e9f92ac452f874a164b3f5ca35454435d718568635909cc3f4`. O teste público reproduz o corpus LF; a revisão independente confirmou o fechamento no HEAD `5f37f5a`. Nenhuma outra lacuna material, scope creep ou erro de implementação foi identificado.

Revisão final: Standards — 2 julgamentos corrigidos, 0 violações/pendências; Spec — 1 achado P1 corrigido, 0 pendências. Nenhum problema restante em ambos os eixos.
