# ADR 0053: Regra de empate nos limites dos diagnósticos

- Status: Accepted
- Data: 2026-12-11
- Escopo: motor da regressão linear (diagnósticos, diagnóstico complementar e sugestões de saneamento) e campanha de referência

## Contexto

Dois diagnósticos decidem comparando com um limite e não tinham regra para o valor que cai exatamente nele ([#53](https://github.com/ale-arc/AIMOB/issues/53)):

- **Faixas de normalidade.** A contagem comparava `|e/s| <= limite`. Em `worked-student`, |e/s| = 1 na aritmética exata, e a contagem da faixa de 68% dependia de o quociente sair `0,9999…` ou `1,0000…02`. A campanha da #22 deixou essa contagem fora do oráculo.
- **Resíduo discrepante.** A política estatística 1.2.0 declara `absolute_at_least` (|r| ≥ 2) e o motor já resolvia o empate dela pela tolerância de `protocols/urban-linear-inference/1.0.0.json` (`inclusiveBoundaryResolution`). Sem política, o motor usava |r| > 2. Com |r| = 2 exato, os dois caminhos discordavam.
- **Sugestões de saneamento e faixa dos gráficos.** Usavam |r| > 2 fixo, enquanto o diagnóstico `outliers` seguia a política efetiva. Com uma política de caso que mudasse `residualOutlier`, o diagnóstico e as sugestões apontavam elementos diferentes (achado da #54).

## Decisão

1. **Uma regra de empate só.** O valor e o limite coincidem quando `||valor| − limite| ≤ 64·ε·max(|valor|, |limite|)`, sem arredondamento decimal. É a mesma tolerância que o protocolo de inferência já declarava para `absolute_at_least`; o motor a implementa uma vez (`linear::policy::on_boundary`) e a usa em todas as comparações inclusivas.
2. **Faixas de normalidade: o limite está dentro da faixa.** O resíduo padronizado conta na faixa quando `|e/s| ≤ limite` ou empata com ele. Os limites (1; 1,64; 1,96) não mudam.
3. **Sem política, o critério da política.** O caminho sem política efetiva marca discrepante com |r| ≥ 2 e o mesmo empate. O valor 2 não muda.
4. **Sugestões e gráficos seguem a política efetiva.** As sugestões de saneamento e a faixa ±limite do gráfico de resíduos recebem o mesmo `Screening` do diagnóstico `outliers`: marcam os mesmos elementos e publicam o limiar efetivo.
5. **O oráculo declara a mesma regra.** `derive-oracle.py` conta dentro da faixa o |e/s| a menos de `1e-6` do limite, que é empate na aritmética exata. A contagem da faixa de 68% do `worked-student` volta ao oráculo, com o hash novo em `test/reference/linear-policy.v1.json`.

## Complemento (#114, 2026-12-12)

- **O operador é publicado.** Cada família de sugestões traz `operator` (`>=`, `>` ou `<`) e `absolute` ao lado do `threshold`, e a tela escreve o critério a partir deles ("|r| ≥ 2"). A entrada declara o contrato `urban-linear-sanitation@1.0.0` em `sanitation_contract`; sem ele, uma entrada selada antes reproduz o mesmo bloco e o mesmo hash.
- **A campanha confere o empate.** `worked-outlier-tie` tem um elemento com |r| = 2 exato, provado em aritmética racional pelo oráculo.
- **Cook fica de fora.** Com o operador estrito sem tolerância, o arredondamento decide o lado do empate exato em 4/n ([#180](https://github.com/ale-arc/AIMOB/issues/180)).

## Consequências

- Na #53, a forma do resultado não muda: nenhum campo novo, nenhum contrato de fio versionado. Mudam valores só no empate exato: a contagem de uma faixa, a marcação de |r| = 2 sem política e, com política de caso, as sugestões e a faixa do gráfico.
- O produtor do motor não sobe nesta mudança; a rastreabilidade por versão do motor é tratada na [#105](https://github.com/ale-arc/AIMOB/issues/105).
- Os operadores estritos (`absolute_greater_than`, `greater_than`, `less_than`) continuam sem tolerância: o empate fica do lado de fora, como o operador declara.
