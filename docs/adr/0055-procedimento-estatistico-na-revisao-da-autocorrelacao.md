# ADR 0055: Procedimento estatístico na revisão da autocorrelação

- Status: Accepted
- Data: 2026-12-12
- Escopo: regime de revisão inferencial da regressão linear (`urban-inference-review`), contrato de assurance do método comparativo linear e bancada do enquadramento

## Contexto

A [ADR 0052](0052-breusch-godfrey-qualificado-pela-campanha-de-referencia.md) qualificou o Breusch–Godfrey LM(1) no escopo serial admitido, mas manteve a família autocorrelação só com os procedimentos gráfico e manual. O avaliador via o teste qualificado como sinal e não podia declarar que a sua conferência se apoiava nele ([#79](https://github.com/ale-arc/AIMOB/issues/79)).

A evidência congelada da família é o diagnóstico inteiro (`autocorrelation:frozen_output`), que fica `skipped` e `not_established`: ele reúne o DW descritivo, a série ordenada e o BG. Qualificá-lo por inteiro estenderia a qualificação do BG ao que não foi qualificado.

## Decisão

1. **Versão nova do protocolo.** `urban-inference-review@1.1.0` admite `statistical` na família autocorrelação quando o resultado traz o BG LM(1) qualificado pela campanha e executado no escopo serial admitido. Fora disso, e nas outras seis famílias, continuam só o gráfico e o manual.
2. **O teste entra como segunda evidência da família.** `autocorrelation:breusch_godfrey_lm_1` aponta para o próprio BG, é `qualified` e admite só `statistical`. A evidência do diagnóstico inteiro não muda: `not_established`, com gráfico e manual. Cada resposta do ato nomeia a evidência que o seu procedimento examina, e o núcleo recusa a combinação cruzada.
3. **O comportamento segue o contrato selado.** O núcleo sela o 1.1.0 nas execuções novas. Requisição ou resultado do 1.0.0 se reproduz como antes, e o reconhecimento, em Rust e em TypeScript, recusa `statistical` em autocorrelação sob ele, mesmo com o BG qualificado.
4. **A recusa diz o motivo.** Ela nomeia a família, a versão do protocolo e, quando falta o teste qualificado, a razão publicada pelo motor.
5. **Contrato de assurance.** `direct_comparative_linear@1.4.0` acrescenta ao BG qualificado a referência ao protocolo de revisão (`reviewProtocol`), com a regra de hash da [ADR 0054](0054-forma-canonica-da-arvore-de-assurance.md).

Esta decisão substitui, no item 4 da ADR 0052, só a frase que restringe a família à conferência manual. O DW continua descritivo, e a conclusão da família continua sendo do avaliador.

## Consequências

- A bancada oferece o teste executado em autocorrelação só quando os requisitos congelados o admitem, e não o escolhe por conta própria: o procedimento inicial segue manual.
- Ao partir de uma conferência anterior, a conclusão apoiada no BG volta para rever quando a decisão do teste muda, quando ele deixa de ser executado ou quando a execução não admite o procedimento. A última regra vale para todas as famílias.
- O produtor do motor e a versão de montagem do laudo não mudam. O laudo transcreve a versão do protocolo e o procedimento declarados no ato. Na resposta apoiada no teste, ele apresenta o BG como a execução e o DW como evidência descritiva, em vez de chamar a família de não executada. Essa resposta não existia antes, então nenhum laudo já emitido muda de texto.
