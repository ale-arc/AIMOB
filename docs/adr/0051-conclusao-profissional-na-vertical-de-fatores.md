# ADR 0051: conclusão profissional na vertical de fatores

- Status: Accepted
- Data: 2026-12-11
- Issue: [#47](https://github.com/ale-arc/AIMOB/issues/47)
- Substitui: item 3 da [ADR 0045](0045-memoria-de-fatores-offline.md)

## Contexto

A [ADR 0045](0045-memoria-de-fatores-offline.md) deixou a prontidão da memória e o domínio de adoção central sempre bloqueados, porque a família do IC80 da média (`student-mean-ic80-candidate` 1.0.0) não tinha qualificação científica. Sem ela, o tratamento por fatores terminava em evidência e não chegava ao laudo do caso.

## Decisão

1. **A qualificação vem de um estudo versionado, não de declaração.** O contrato `urban-factor-mean-interval` 1.1.0 (produtor 4.1.0) traz a família 1.1.0 e o estudo `student-mean-ic80-scope-qualification` 1.0.0. O estudo fixa o escopo e um oráculo independente do quantil t (tabela NIST, formas fechadas para gl 2 e 4 e a borda de Cornish-Fisher), que o teste do motor confere contra o cálculo.
2. **Escopo qualificado.** Fatores externos e fixos, com proveniência e no campo de aplicação; referência no próprio avaliando; amostra sem exclusões (cobertura nominal de 80%) ou saneada por Chauvenet com cada exclusão confirmada por ato F4 sobre a prévia, num prefixo consecutivo (cobertura condicional, registrada como limitação no laudo). O runtime compila o saneamento a partir dos atos e recibos; o motor só confere a coerência.
3. **Fora do escopo segue evidência, com o motivo nomeado.** Fatores estimados na amostra, critério legado do IC, exclusão sem ato, reintrodução sem nova análise, prévia obsoleta, paradigma sem correspondência e desvio-padrão nulo deixam o resultado como `limited_mean_interval`, sem precisão, adoção ou conclusão.
4. **Adoção só central, de valor de mercado.** Pontual igual a C, sem intervalo resultante. Pedida a avaliação intervalar, I (IC80) e B (campo de arbítrio) saem separados e I∩B como admissível, sem herdar a cobertura de 80%. A precisão (Tabela 5) usa a amplitude de I, nunca a da interseção. Preço, IP e arbitramento são recusados, inclusive na decisão.
5. **Responsabilidade pelo caminho da regressão.** A decisão de adoção é registrada pelo mesmo caminho das decisões de regressão, selada pelo perfil local. O código não tem vínculo de ART/RRT; quando existir, entra nesse mesmo caminho.
6. **Prontidão sem revisão independente.** A prontidão da memória pede revisão atual, fundamentação, precisão e a decisão responsável; não pede revisão independente nem assinaturas. A memória continua rascunho de evidências: nunca é submetida, aprovada ou publicada.
7. **A conclusão entra no laudo do caso.** A montagem do laudo passa a v8 e inclui, na seção de conclusão, o IC80 qualificado, a cobertura ou a limitação, I, B e I∩B, a precisão por I e o enquadramento item a item. Laudos v7 continuam conferidos pela montagem v7.
8. **Resultados selados antes da mudança são anteriores.** Um resultado 1.0.0 é lido como está, sem recálculo nem promoção.

## Consequências

- O fio IPC muda (`ASSEMBLY_VERSION` 8 e as fixtures de fio); os contratos TS aceitam 1.0.0 e 1.1.0, com precisão, adoção e conclusão abrindo juntas.
- O plano documental e a conversão de magnitude continuam com elegibilidade própria toda falsa; só transcrevem a qualificação do IC80.
- A memória gerada depois da decisão transcreve na responsabilidade a decisão e o profissional que ela identifica ([#61](https://github.com/ale-arc/AIMOB/issues/61)), na montagem `factor-evidence:1.1.0`. Sem decisão, a responsabilidade continua pendente. As memórias 1.0.0 seguem conferidas como foram gravadas, e a montagem do laudo não muda.
- Ampliar o escopo (fatores estimados, paradigma, outros critérios de saneamento) exige nova versão do estudo e do contrato.
