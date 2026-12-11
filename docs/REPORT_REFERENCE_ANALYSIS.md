# Matriz de cobertura — relatório de especificação

## Objetivo

Este registro transforma a estrutura de um relatório técnico de avaliação imobiliária fornecido como referência em requisitos verificáveis do AIMOB. Ele descreve funcionalidades e evidências; não reproduz a redação, a identidade ou os dados do documento de origem.

Cada requisito deve manter três camadas separadas:

1. **Cálculo** — produzido e versionado pelo motor analítico.
2. **Visualização** — apresentado no workbench e no relatório sem recalcular no navegador.
3. **Julgamento profissional** — pendência, justificativa e aprovação do avaliador/revisor; nunca inferido automaticamente.

## Cobertura extraída

| Seção de especificação | Estado no AIMOB | Próxima entrega ou limite |
| --- | --- | --- |
| Identificação do trabalho, modelo, data, tipologia e contagens | Parcial | Consolidar no cabeçalho do dossiê e no relatório acionado pelo workbench. |
| Inventário de variáveis: nome, tipo, classificação, descrição e uso | Entregue | Matriz técnica congela as declarações do avaliador e o resultado da execução. |
| Estatística descritiva | Entregue | Média, mediana, dispersão, quartis, mínimo e máximo vêm do motor. |
| Correlação, ANOVA, F e significância | Entregue | Mostrar sempre a escala transformada do modelo. |
| Equação, transformações e testes dos coeficientes | Entregue | A memória preserva coeficiente, erro-padrão, t, p-valor e intervalo. |
| Normalidade, resíduos, outliers e influência | Entregue | Q-Q, resíduos × ajustados, observações, Cook e aderência observado × estimado vêm do motor, com a reta y = x no domínio publicado e o resíduo relativo por elemento. |
| Correlações parciais | Entregue como evidência informativa | O motor usa a matriz de precisão na escala transformada e controla as demais variáveis; não produz enquadramento automático. |
| Elasticidades no ponto médio | Parcial | O motor calcula elasticidades na projeção; o ponto médio só será exibido quando sua definição estiver registrada na execução. |
| Fundamentação e precisão | Parcial | A régua já separa checagens automáticas da revisão profissional; ampliar para um quadro auditável por requisito, sem declarar grau final automaticamente. |
| Tabelas de amostra e de resíduos | Entregue | O livro carrega observado, estimado, studentizados, DFFITS, DFBETAS, alavancagem e Cook, e tanto ele quanto o laudo publicam o percentual residual único da ADR 0017 sob o rótulo "Resíduo % (÷ observado)", que declara o divisor; os filtros de evidência recortam a tabela pelos critérios publicados pelo motor (política estatística, maiores resíduos relativos e escalares indisponíveis) com contagem de elementos alcançados e convivência com a ordenação. |
| Imóvel avaliando, intervalos e campo de arbítrio | Entregue | Projeções nomeadas conservam intervalos, extrapolação e arbitragem por imóvel. |
| Estimativas por moda, mediana e média | Não implementado intencionalmente | Não será exibida retransformação como média/moda/mediana sem método estatístico validado e documentado. |
| Laudo DOCX/PDF | Parcial | O gerador já recebe projeções auditáveis; falta o acionamento e a exportação no workbench. |

## Ordem de implementação orientada ao relatório

1. Aderência observado × ajustado e livro completo de resíduos com filtros de evidência. — Entregue.
2. Quadro de fundamentação com evidência, referência, impacto, automação e pendência profissional.
3. Metadados técnicos do dossiê e acionamento do relatório pelo workbench.
4. Correlações parciais e elasticidades no ponto médio, após validação metodológica.

## Critérios de aceite

- Nenhum número exibido em tabelas, gráficos ou relatório é calculado independentemente pela interface.
- Cada execução permite rastrear entrada, motor, transformações, resultado, checagem e decisão profissional.
- O sistema diferencia explicitamente intervalo estatístico, campo de arbítrio e juízo técnico.
- Um grau candidato não é apresentado como homologação ou substituto da responsabilidade técnica.
