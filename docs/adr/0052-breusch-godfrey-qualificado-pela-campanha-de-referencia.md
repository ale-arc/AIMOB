# ADR 0052: Breusch–Godfrey LM(1) qualificado pela campanha de referência

- Status: Accepted; item 4 substituído em parte pela [ADR 0055](0055-procedimento-estatistico-na-revisao-da-autocorrelacao.md), que admite o procedimento estatístico na revisão da autocorrelação
- Data: 2026-12-11
- Escopo: AIMOB Urbano, contrato de diagnósticos complementares, contrato de assurance do método comparativo linear e campanha de referência

## Contexto

O motor calcula o Breusch–Godfrey LM com uma defasagem desde o contrato `urban-linear-diagnostics@1.0.0`, mas o publica só como `candidate_p_value`: sem oráculo independente, a declaração do escopo serial não basta para qualificar a inferência. O desenho do teste já estava decidido na política de diagnósticos urbanos ([aimob-privado #657](https://github.com/ale-arc/aimob-privado/issues/657#issuecomment-6003315701)) e confirmado na [especificação #13](https://github.com/ale-arc/AIMOB/issues/13): LM(1), resíduos defasados preenchidos com zero, referência qui-quadrado com 1 grau de liberdade, só sob protocolo serial admitido e nunca na ordenação pelos ajustados. O alpha serial de 5% já está na política estatística 1.2.0.

Faltava o oráculo. A [#36](https://github.com/ale-arc/AIMOB/issues/36) o leva à campanha de referência e promove o valor-p.

## Decisão

1. **A qualificação vem do oráculo, não da declaração.** A campanha de referência ganha `test/reference/serial.v1.json`, derivado de `acorr_breusch_godfrey(nlags=1)` do statsmodels 0.14.6 e conferido contra o algoritmo publicado de `lmtest::bgtest(order = 1, fill = 0)`. Versões, preenchimento zero e tolerância (`1e-7`) foram fixados antes da comparação com o motor. A política da campanha sobe para 1.2.0 e sela o hash do oráculo.
2. **Versão nova do contrato de diagnósticos.** `urban-linear-diagnostics@1.1.0` declara o BG LM(1) como teste inferencial qualificado no escopo serial admitido e nomeia o oráculo e a versão da campanha que o qualificaram. Sob ele, o BG publica `p_value`, `classification: inferential`, `qualification: established_by_reference_campaign`, `inferential_execution_status: completed` e a decisão contra o alpha serial. Fora do escopo admitido, o BG continua sem estatística nem valor-p, com o motivo.
3. **O comportamento segue o contrato selado na requisição.** O núcleo passa a selar o 1.1.0 nas execuções novas. Uma requisição ou um resultado selado pelo 1.0.0 continua produzindo e sendo reconhecido com o candidato: execuções históricas não são recalculadas nem renomeadas, e o reconhecimento recusa um resultado 1.0.0 que traga valor-p. O produtor do motor não muda; a identidade do contrato no resultado já distingue as duas leituras.
4. **O DW continua descritivo.** A estatística, a faixa de triagem 1,5–2,5 e `p_value: null` não mudam. A família de autocorrelação continua em revisão profissional (`manual`), com evidência gráfica e exame do avaliador; o BG qualificado é um sinal da revisão (`breusch_godfrey_lm1`, evidência `qualified`), não a conclusão da família.
5. **Contrato de assurance 1.2.0.** `assurance/contracts/direct_comparative_linear/1.2.0.json` registra o teste qualificado (`qualifiedInferentialTests`), o cenário de falha `serially-correlated-residuals` e passa a referenciar a política estatística 1.2.0, que já continha o alpha serial. A política estatística não muda.
6. **Bancada e laudo leem a saída congelada.** `InferenceDiagnostics` e a renderização do enquadramento transcrevem o BG qualificado do resultado; nenhum dos dois recalcula. A montagem do laudo já carregava os diagnósticos inteiros, então a `ASSEMBLY_VERSION` não muda.

## Consequências

- Uma avaliação com escopo serial admitido passa a ter um teste inferencial de autocorrelação de primeira ordem. Na amostra transversal urbana, que é a regra, nada muda para o avaliador.
- O segundo comparador entrou como algoritmo refeito em NumPy. `test/reference/derive-bgtest.R` roda o pacote R `lmtest` 0.9-40 nas mesmas entradas; com R disponível, a saída dele entra em `serial-lmtest.v1.json` e a derivação recusa divergência.
- Mais de uma defasagem, DW inferencial (Pan ou Imhof), painéis e dependência espacial continuam fora.
