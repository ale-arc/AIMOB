# ADR 0029: orientação dos eixos do gráfico de aderência observado × estimado

- Status: Accepted
- Data: 2026-08-29
- Escopo: AIMOB Urbano, gráfico de aderência do workbench, laudo e documentação de domínio

## Contexto

O protótipo aprovado da [#98](https://github.com/ale-arc/aimob-privado/issues/98) (seção 7) e a implementação entregue na [#134](https://github.com/ale-arc/aimob-privado/issues/134) desenhavam o gráfico de aderência com o **valor estimado na abscissa** ($X$) e o **valor observado na ordenada** ($Y$).

A ABNT NBR 14653-2:2011, no item sobre verificação do poder de predição do modelo (A.2.1.1), prescreve expressamente a orientação inversa:

> *"O poder de predição do modelo deve ser verificado a partir do gráfico de preços observados na abscissa versus valores estimados pelo modelo na ordenada, que deve apresentar pontos próximos da bissetriz do primeiro quadrante."*

Como a reta de referência do gráfico é a identidade ($y = x$), a inversão dos eixos equivale a uma reflexão em torno da bissetriz do primeiro quadrante, preservando a leitura da dispersão. Contudo, a norma é explícita sobre a alocação de cada variável aos eixos cartesianos. Manter o protótipo da #98 contraria a letra da norma; seguir a norma contraria a convenção visual daquele protótipo.

A divergência foi identificada durante a resolução da [#287](https://github.com/ale-arc/aimob-privado/issues/287) ([ADR 0017](0017-um-so-percentual-residual-dividido-pelo-observado.md)) e aberta para decisão técnica formal na [issue #376](https://github.com/ale-arc/aimob-privado/issues/376).

## Decisão

1. **Abscissa ($X$) carrega o valor observado ($y_{obs}$)** e **ordenada ($Y$) carrega o valor estimado ($\hat{y}$)** no gráfico de aderência, em estrita observância à ABNT NBR 14653-2:2011 (item A.2.1.1).
2. **O protótipo aprovado da #98 fica formalmente superado** quanto à ordem dos eixos do gráfico de aderência.
3. **O nome canônico `"Aderência observado × estimado"` é preservado**, refletindo a convenção matemática padrão de eixos ($X \times Y$ / Abscissa $\times$ Ordenada).
4. **Harmonização integral no workbench**:
   - As coordenadas SVG mapeiam `cx` ao valor observado e `cy` ao valor estimado.
   - O rótulo do eixo horizontal exibe `"Observado"` e o do eixo vertical exibe `"Estimado"`.
   - O texto de cada ponto (`<title>`) declara primeiro o valor observado e depois o estimado: `Elemento: observado <val>, estimado <val>, resíduo relativo (÷ observado) <val>`.
   - A descrição acessível (`aria-label`) e a Seção 7 do relatório DOCX (que já ordenava Observado antes de Estimado) permanecem consistentes com essa convenção.

## Consequências

- O gráfico do workbench passa a coincidir com a prescrição literal da norma, eliminando qualquer risco de apontamento ou ressalva por revisores e peritos em auditorias de laudos.
- A ordem de leitura é unificada em $(X, Y)$ em todas as superfícies: título, eixos, tooltip de pontos e tabelas de diagnóstico.
- Nenhuma alteração é necessária no motor de inferência nem no contrato `FitAdherence`: o motor continua publicando o domínio comum $[min, max]$ e os pares de valores `observed` e `fitted` na escala original da amostra.
