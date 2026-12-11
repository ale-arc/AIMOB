# Evidências científicas da reconstrução da regressão Rust

> Atualização: os principais erros identificados nesta inspeção foram corrigidos em `aimob-engine`, com oráculos independentes de OLS/HC0–HC3, Student t e testes de domínio matemático. Python foi retirado; suas referências nesta investigação correspondem ao predecessor no commit `b121901b8706c1d01017f8896440a023c5e77253`. As lacunas remanescentes estão em `docs/IMPLEMENTATION_STATUS.md`; não há claim de homologação.

- Data: 2026-10-03. Inspeção estática do checkout em andamento, não prova de homologação.
- Fontes locais: [CONTEXT](../../CONTEXT.md), [perfil NBR v4](../../normative/profiles/NBR14653-2-2011.v4.json), [regressão Python](../../services/analytics/src/aimob_analytics/regression.py), [kernel Rust copiado](../../crates/aimob-engine/src/linear/regression.rs), [math](../../crates/aimob-engine/src/linear/math.rs), [transforms](../../crates/aimob-engine/src/linear/transforms.rs).
- Não alterei código nem executei o motor. Os números do caso dourado foram calculados por fórmulas independentes, com aritmética PowerShell; não são saída de Python legado nem do kernel Rust.

## Riscos prioritários

1. **Diagnósticos positivos fabricados.** Na versão inspecionada, outliers e influência publicam `statistic=0`, `status=met` e mensagens de ausência; saneamento sempre retorna lista vazia. Isso ocorre mesmo quando resíduos studentizados/Cook calculados ultrapassam os próprios limiares. Python deriva índices, contagens e sugestões da evidência. Até haver implementação, declarar diagnóstico indisponível com motivo; jamais met ou ausência comprovada.

2. **Retransformação declarada e não aplicada.** Rust devolve `request.retransformation_method`, mas estimativas usam apenas `invert_transform` e `retransformation_details=None`. Python implementa `duan_smearing` e `half_variance_log`, distinguindo mediana pela inversa e correção da média; fora de log, half-variance degrada explicitamente. Restringir o contrato a `inverse_function` enquanto outros métodos não estiverem implementados, ou portar realmente o estimador. Não aceitar declaração que muda o hash mas não o cálculo.

3. **Normalidade incorretamente nomeada e disponível.** Rust calcula `g1²/var(g1) + g2²/var(g2)`, rotulando-o D'Agostino-Pearson. Este não é o algoritmo dos z-scores transformados de skewtest/kurtosistest, e roda também em n=4–7. Python usa SciPy normaltest apenas n>=8 e Shapiro-Wilk abaixo disso. A documentação oficial exige ao menos oito observações. Implementar o método correto ou publicar indisponível; não produzir p-value com nome indevido. [SciPy normaltest](https://docs.scipy.org/doc/scipy/reference/generated/scipy.stats.normaltest.html).

4. **Degeneração vira zero ou certeza artificial.** Com SSE=0, Rust fixa F=0 e t=0 quando erro-padrão é zero, resultando p=1 em lugar de indisponibilidade/limite matemático. Studentizados e Cook também recebem zero; variâncias negativas são truncadas e variância excluída ganha piso positivo. Portanto o caso perfeito pode parecer não significativo e sem influência examinada. `CONTEXT` exige número indisponível com razão, não zero substituto. Critérios informacionais com `ln(0)` precisam de política explícita, sem infinitos serializados como null sem motivo.

5. **Instabilidade e overflow não guardados.** Solução por equações normais X'X + Gauss-Jordan usa limiar absoluto 1e-14, sem escala/condicionamento e sem conferência de finitude. Quadrados de valores finitos grandes, somas e exp podem transbordar; `partial_cmp(...).unwrap()` pode panic com NaN interno. Entradas finitas não asseguram cálculo finito. Antes de publicar, verificar transformações/matrizes/coefs/resíduos/projeções; recusar ajuste instável ou indisponível. Uma solução futura QR/SVD deve ter prova própria, não apenas novo crate.

6. **Intervalos retransformados atravessam domínio inválido.** Para Y inverse, CI transformado [-1,1] produz endpoints [-1,1] ordenados como intervalo finito, embora haja singularidade em zero e imagem desconexa/ilimitada. Para Y sqrt, inverter quantis negativos por z² perde monotonicidade. Para Y square negativo, raiz positiva perde o ramo do sinal. Validar domínio/ramo sobre o intervalo completo e publicar indisponibilidade específica. Comparação com legado não substitui essa prova matemática.

## Resultados por avaliando e perfil

- Projeções múltiplas, CI da média separado de predição individual, quantil t e retirada de grau III incondicional já aparecem corrigidos; não foram reabertos como achados.
- O compilador envia `profile_document` v4, mas o kernel inspecionado não o interpreta e publica default `2011.v3` com hash fixo. `profile` arbitrário e `policy` também são ecoados sem verificação de identidade. Publicar versão real de motor/perfil e resolver documento/hash verificados; não carimbar política que não governou as fórmulas.
- A norma armazenada distingue limiares III/II/I: contagem 6/4/3 vezes k+1, regressores .10/.20/.30, modelo .01/.02/.05. A classificação precisa ler o perfil; checks mínimos fixos não substituem a matriz nem os itens profissionais.
- Extrapolação é automática por avaliando no perfil, com proibição para dicotômica/códigos e limites de fronteira/variação. Rust a marca manual e não calcula evidência. Isso permite projeção estatística, mas deve declarar enquadramento automático incompleto; não permitir conclusão de grau por ausência de exame.
- Tabela 5 usa CI **80%**, amplitudes 30/40/50%; não enquadrar um CI declarado 50%/95% com esses limites. A.10 intersecta campo de arbítrio com CI de valor de mercado ou intervalo de predição de preço, conforme objetivo. A largura calculada sozinha não implementa esses atos profissionais.
- Elasticidade é publicada como beta em todas transformações. Até na identidade ela é beta*x/ŷ, depende do avaliando e pode ser indisponível. Não expor o coeficiente com esse nome; calcular por derivadas das transformações e ponto da projeção.
- HC0–HC3 e alerta de divergência HC3 estão ausentes. Isso não invalida todo ajuste OLS, mas impede afirmar que a pendência foi examinada ou que clássico/robusto concordam. Publicar indisponibilidade; preservar fronteira entre apoio metodológico e grau normativo.

## Caso dourado independente para smoke OLS

Transformações identidade, intercepto, confiança 80%; seis pares:

```json
{"rows":[{"x":0,"y":2},{"x":1,"y":2},{"x":2,"y":5},{"x":3,"y":7},{"x":4,"y":8},{"x":5,"y":12}],"dependent_variable":"y","independent_variables":["x"],"confidence_level":0.8,"projection":{"x":2.5},"projections":[{"subject_property_id":"center","designation":"Centro","values":{"x":2.5}},{"subject_property_id":"edge","designation":"Extremo","values":{"x":5}}]}
```

Derivação: y=1+2x+e, e=[1,-1,0,0,-1,1]. Somatório e=0 e somatório xe=0, logo beta=[1,2] exatamente. SSE=4, df=4, MSE=1, xbar=2.5, Sxx=17.5, TSS=74, R²=70/74=35/37, F=70. Leverage da média em x0: h0=1/6+(x0-2.5)²/17.5. SEmean=sqrt(h0), SEprediction=sqrt(1+h0).

Quantil t(4,.90)=1.5332062740589436. Independência do oráculo: da densidade Student t documentada, integrar df=4 fornece F(t)=1/2+3u/4-u³/4, u=t/sqrt(4+t²). Resolver u³-3u+1.6=0 no ramo (0,1) fornece esse quantil, sem chamar a função t do motor. [Densidade Student t oficial](https://docs.scipy.org/doc/scipy/reference/generated/scipy.stats.t.html).

| Resultado | Valor esperado |
| --- | --- |
| Intercepto / coeficiente x | 1 / 2 |
| CI80% intercepto | [-0.10965323341404, 2.10965323341404] |
| CI80% coeficiente x | [1.63349359944675, 2.36650640055325] |
| Centro x=2.5: estimativa | 6 |
| Centro: CI80% média | [5.37407115968697, 6.62592884031303] |
| Centro: PI80% observação | [4.34394795010865, 7.65605204989135] |
| Extremo x=5: estimativa | 11 |
| Extremo: CI80% média | [9.89034676658596, 12.10965323341404] |
| Extremo: PI80% observação | [9.10736908583846, 12.89263091416154] |

Tolerância absoluta 1e-7 para saída arredondada em oito casas. Exigir duas identidades de projeção preservadas e PI maior que CI. Este caso comprova coeficientes/intervalos básicos, não normalidade, robustez, extrapolação, precisão normativa nem equivalência integral.

Negativos mínimos adicionais: matriz singular; Y constante; SSE zero com inferência tipada; transformação com overflow; inverse CI cruzando zero; avaliando com transformação fora de domínio; outlier/influência que não pode produzir mensagem de ausência automática. Fora desse escopo, não declarar paridade científica completa.

## Caso dourado independente HC0/HC3

Conforme pedido adicional da implementação, usar x=[1,2,3,4,5], y=[2,4,5,4,5], intercepto e identidade. Coeficientes exatos b0=11/5=2.2, b1=3/5=.6; resíduos [-4/5,3/5,1,-3/5,-1/5]; SSE=12/5=2.4; df=3; MSE=4/5=.8. Leverages [3/5,3/10,1/5,3/10,3/5].

Fórmula independente: V_HC0=(X'X)^-1 X'diag(e²)X(X'X)^-1; HC3 troca cada e² por e²/(1-h)². Centralizar z=x-3 facilita a conta: matriz inversa em [1,z] é diag(1/5,1/10). Voltar a b0=gamma0-3*b1 transforma a covariância exatamente. Essa é a definição de HC3 documentada na [referência Statsmodels](https://www.statsmodels.org/stable/generated/statsmodels.regression.linear_model.RegressionResults.HC3_se.html), não saída da implementação Python.

| Quantidade | HC0 | HC3 |
| --- | --- | --- |
| Var(b0) | 687/1250 = .5496 | 55929/19600 = 2.85352040816327 |
| Cov(b0,b1) | -159/1250 = -.1272 | -69/98 = -.704081632653062 |
| Var(b1) | 43/1250 = .0344 | 181/980 = .184693877551021 |
| SE(b0) | .741350119714026 | 1.6892366347446 |
| SE(b1) | .185472369909914 | .429760255899752 |
| Var média em x=3 | 12/125 = .096 | 5709/19600 = .291275510204082 |
| SE média em x=3 | .309838667696593 | .539699462853245 |

Estimativa média em x=3=4. Na inferência clássica, SEmean=sqrt(.8/5)=.4; com t(3,.90)=1.6377443536962095, CI80 clássico=[3.34490225852152,4.65509774147848].

Se o contrato robusto escolher **explicitamente Student com df=3**, os intervalos da média são HC0=[3.49256347142315,4.50743652857685] e HC3=[3.11611025201922,4.88388974798078]. Estes dois intervalos não são oráculos para um contrato que use quantil normal: matriz/SE são independentes da distribuição escolhida, mas o intervalo não. Preservar inferência clássica e robusta em campos distintos; coeficientes permanecem iguais. Aritmética de matrizes e raízes conferida via PowerShell, sem executar os kernels.
