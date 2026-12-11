# ADR 0017: um só percentual residual, dividido pelo valor observado

- Status: Accepted
- Data: 2026-08-15
- Escopo: AIMOB Urbano, livro de resíduos do motor de inferência, dossiê de aderência e laudo

## Contexto

Desde a #134 o motor publicava **dois** percentuais por elemento, com divisores diferentes e rótulos parecidos:

- `residual_percent` — resíduo ÷ **observado**, entregue antes do protótipo;
- `residual_ratio_percent` — resíduo ÷ **estimado**, publicado pela #134 como "Razão residual" porque era a medida que o protótipo aprovado da #98 (seções 7 e 10) rotulava como **"Resíduo %"**. No exemplo trabalhado do protótipo, o E-04 (observado 512.000, estimado 460.400) aparece como **+11,2 %** — resíduo ÷ estimado; sobre o observado o mesmo elemento dá +10,1 %.

A #134 não redefiniu o campo entregue: deixou os dois conviverem com o divisor declarado em cada cabeçalho. Ninguém lia um pelo outro, mas o laudo de referência mostra uma coluna só, e dois percentuais parecidos sob divisores distintos é ambiguidade que um laudo não deve carregar.

### O que a norma prescreve

A ABNT NBR 14653-2:2011 **não prescreve percentual residual por elemento**. A análise por elemento que ela descreve é toda em resíduos **padronizados adimensionais**: histograma dos resíduos padronizados e faixa [−2; +2] no gráfico contra os ajustados (A.2.1.2 b), frequências relativas em [−1; +1], [−1,64; +1,64] e [−1,96; +1,96] (A.2.1.2 c), pontos influenciantes por Cook ou Mahalanobis (A.2.1.6).

Os únicos percentuais da norma "em torno de um valor" são o **campo de arbítrio de ±15 %** (8.2.1.5.1) e a **amplitude do intervalo de confiança de 80 %** da Tabela 5 (≤ 30 %/40 %/50 %) — ambos em torno da **estimativa de tendência central do avaliando**, não medida de elemento da amostra. Adotar o estimado como divisor do resíduo de elemento convidaria exatamente essa leitura cruzada, atribuindo à norma um critério que ela não prescreve — o que a ADR 0008 já veda.

### O que a prática consagrada define

A premissa registrada na #287 de que a inspeção de um programa de referência sustentaria as duas colunas **não se confirmou**. Os "resíduos padronizados pela estimativa e pela regressão" observados nesse programa não são dois divisores: são duas **escalas** — resíduo relativo da regressão (variável dependente possivelmente transformada) e da função estimativa (dependente sempre na forma direta). A prática de mercado define os dois casos pela mesma fórmula, `(Observado − Estimado) ÷ Observado`, com a boa prática de evitar valores acima de 40 % em ambos.

O divisor consagrado, portanto, é o **observado** — e é o que o campo já entregue mede.

Decidido em sessão humana na issue [Decidir o divisor e o rótulo do percentual residual no livro de resíduos](https://github.com/ale-arc/aimob-privado/issues/287).

## Decisão

1. **Um só percentual residual por elemento: resíduo ÷ valor observado**, em pontos percentuais. É o `residual_percent` já entregue, e **sua semântica não muda** — nenhum campo de contrato é redefinido por baixo de quem já o lê.
2. **O rótulo declara o divisor**: "Resíduo % (÷ observado)", no livro do workbench e no laudo. O divisor é escrito, nunca subentendido, mesmo sem coluna concorrente ao lado.
3. **`residual_ratio_percent` sai do contrato do motor**, no livro (`ObservationDiagnostic`) e no ponto de aderência (`FitAdherencePoint`), junto com `residual_ratio_rank`. É **remoção de campo em contrato versionado** — mudança material, declarada aqui, não silenciosa. O ponto de aderência passa a publicar `residual_percent` e `residual_rank`.
4. **O destaque da aderência ordena pelo mesmo número da coluna do livro.** O dossiê gráfico e a tabela citam o mesmo percentual para o mesmo elemento; o posto continua sendo ordenação publicada pelo motor, não veredito.
5. **O laudo publica essa coluna única.** Nenhuma superfície — laudo, workbench ou dossiê — exibe um segundo percentual residual sob outro divisor.
6. **Nenhum limiar entra junto.** Os 40 % da prática de mercado são leitura para investigação. Classificar, alertar ou sinalizar por eles seria matéria da política estatística verificada (ADR 0008) e não nasce nesta decisão.

## Consequências

- O rótulo "Resíduo %" do protótipo da #98 passa a designar ÷ observado. O E-04 do exemplo trabalhado exibe **+10,1 %**, não +11,2 %: o protótipo estava certo no rótulo e o número é que mudava de medida.
- Quem lia o destaque da aderência e a coluna do livro como dois números diferentes passa a ler o mesmo.
- Execução gravada antes desta ADR carrega os campos antigos: o ponto de aderência histórico mostra o percentual como indisponível ("—") e não recebe destaque, no mesmo tratamento que a interface já dá a resultado de versão anterior. Reexecutar o modelo republica o campo.
- O motor perde a medida ÷ estimado. Se ela voltar a ser necessária — para transferir erro relativo ao avaliando, onde não há valor observado —, volta como decisão própria e com nome que não colida com o resíduo relativo, jamais como segunda coluna do livro.
