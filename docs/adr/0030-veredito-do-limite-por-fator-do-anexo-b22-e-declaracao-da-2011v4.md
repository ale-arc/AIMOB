# ADR 0030: veredito de warning para o fator fora do intervalo do Anexo B.2.2 e migração da vertical de fatores para a identidade 2011.v4

- Status: Accepted
- Data: 2026-08-29
- Escopo: vertical de tratamento por fatores (`aimob_analytics.factors`), perfil normativo `NBR14653-2@2011.v4`, diagnósticos de execução e régua do laudo

## Contexto

A conferência no texto integral da NBR 14653-2:2011 ([#240](https://github.com/ale-arc/aimob-privado/issues/240), [ADR 0019](file:///c:/Users/alexa/Documents/Extras/AIMOB/docs/adr/0019-conferencia-dissolve-lacuna-em-identidade-nova.md)) apurou que o item B.2.2 fixa o intervalo 0,50 a 2,00 por fator isolado como critério definitório de dado de mercado com atributos semelhantes (`nature: "definitional"`). Apurou também que a norma **não prescreve consequência**: não manda excluir o dado que fique fora desse intervalo (`consequencePrescribed: false`).

O motor de tratamento por fatores, contudo, emitia `status: "blocked"` quando um fator violava o intervalo. Esse crivo, que já existia atrás da guarda da lacuna declarada, passou a valer na identidade conferida (`NBR14653-2@2011.v4`). Ao emitir `blocked`, o produto bloqueava a execução por um critério que a norma define sem mandar aplicar, incorrendo no defeito que a [ADR 0008](file:///c:/Users/alexa/Documents/Extras/AIMOB/docs/adr/0008-politica-estatistica-como-dado-verificado.md) nomeia: atribuir à norma um critério ou sanção que ela não prescreve.

A decisão foi alinhada em sessão síncrona na issue [#385](https://github.com/ale-arc/aimob-privado/issues/385) para resolver o veredito, definir a governança da consequência, autorizar a vertical a declarar a identidade `2011.v4` e blindar a relação entre o Anexo B.2.2 e a Tabela 3.

## Decisão

1. **Veredito `warning` para o diagnóstico `factor_limits`.**
   Quando qualquer fator individual de um elemento da amostra estiver fora do intervalo [0,50; 2,00], o diagnóstico `factor_limits` emitido pelo motor assume `status: "warning"` (com `execution_status: "completed"` e as violações detalhadas em `details.breaches`). Não se emite `blocked` porque a norma não manda excluir o elemento nem invalida o cálculo.

2. **A consequência é evidência diagnóstica da execução (sem bloqueio no Portão do Laudo).**
   O alerta de fator fora do intervalo do B.2.2 é informação diagnóstica da execução para sustentação e auditoria técnica. Ele **não** ingressa na whitelist restrita de pendências obrigatórias da régua do laudo ([ADR 0024](file:///c:/Users/alexa/Documents/Extras/AIMOB/docs/adr/0024-pendencias-do-motor-na-regua-do-laudo.md)), não exigindo justificativa documental obrigatória para submissão do laudo, uma vez que a repercussão normativa formal no grau de fundamentação já é exercida exclusivamente pelo Item 4 da Tabela 3.

3. **Migração da vertical de tratamento por fatores para a identidade `2011.v4`.**
   A vertical de tratamento por fatores passa a declarar por padrão a identidade `NBR14653-2@2011.v4`, aplicando o limite conferido de B.2.2 sob o veredito corrigido de `warning`. A vertical de regressão permanece declarando a `2011.v3`.

4. **Imutabilidade e reprodução das execuções sob `2011.v2` e `2011.v3`.**
   Execuções históricas fundamentadas nas identidades `2011.v2` e `2011.v3` permanecem perfeitamente ativas e reproduzíveis pelos seus respectivos hashes selados (`profileHash`), emitindo o diagnóstico com a lacuna declarada (`pending_conference: true`, `status: "manual"`, `execution_status: "skipped"`). Nenhuma releitura retroativa é praticada e nenhum alarme de obsolescência é disparado sobre o acervo histórico.

5. **Blindagem conceitual: Anexo B.2.2 vs. Item 4 da Tabela 3.**
   Fica formalmente vedada qualquer confusão ou substituição entre os dois crivos:
   - **Anexo B.2.2**: aplica-se a cada **fator isolado** ($F_i \in [0,50; 2,00]$), com função definitória sobre o conceito de atributos semelhantes, sem grau de fundamentação associado.
   - **Tabela 3, Item 4**: aplica-se ao **conjunto de fatores** (multiplicador de homogeneização global $1 + \sum (F_i - 1)$) de cada elemento da amostra ativa, pontuando e enquadrando a fundamentação nos Graus III, II e I (com sobreposição mandatória para amostras com $n < 5$).

## Consequências

- O motor em `aimob_analytics.factors` conclui execuções contendo fatores fora da faixa de semelhança emitindo `warning` transparente com os detalhes dos elementos afetados.
- A vertical de fatores passa a se beneficiar da conferência oficial do texto integral através da `NBR14653-2@2011.v4`.
- A conformidade do laudo preserva a separação entre o Portão do Método e o Portão do Laudo sem inventar entraves burocráticos não prescritos por norma.
- As suítes de teste de ambos os runtimes (Python e TypeScript) e a documentação de domínio (`CONTEXT.md`, `normative/profiles/README.md`) refletem a governança unificada.
