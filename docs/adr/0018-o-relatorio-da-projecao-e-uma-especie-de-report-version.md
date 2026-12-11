# ADR 0018: o relatório da projeção do avaliando é uma espécie de `report_version`

- Status: Accepted
- Data: 2026-08-15
- Escopo: AIMOB Urbano, módulo `Report`, serviço de relatórios, workbench

## Contexto

As decisões da [#98](https://github.com/ale-arc/aimob-privado/issues/98) criaram um documento novo: o **relatório da projeção do avaliando**, em DOCX e PDF, nas 13 seções da ordem única crescente, cobrindo os itens 10.1 a–m. Ele é **evidência de apoio à decisão profissional**: não é laudo, não declara grau final e não constitui claim de conformidade. Existe justamente *antes* de o laudo ser possível — enquanto pendências profissionais ainda bloqueiam a conclusão.

A implementação ([#135](https://github.com/ale-arc/aimob-privado/issues/135)) tinha de decidir onde ele mora.

## Conflito explícito com a ADR 0005

A ADR 0005 §2 atribui ao módulo `Report` "`ReportAssembly`, versões e artefatos **de laudo**", e §8 exige que `Report` "aceite somente `PreparedConclusionRef + assemblyHash`".

Esta ADR **contraria os dois pontos** e o registra em vez de substituí-los em silêncio (`docs/agents/domain.md`, "Vocabulário e ADRs"):

1. O módulo passa a abrigar uma espécie que **não é laudo**.
2. Essa espécie **não nasce de uma `PreparedConclusion`**. Ela descreve uma execução congelada e a decisão de valor que veio dela — o pipeline de conclusão (ADR 0014) governa o laudo, e o relatório da projeção é anterior a ele por construção.

O restante da ADR 0005 permanece intacto: o laudo continua exigindo `PreparedConclusionRef + assemblyHash`, e nada aqui afrouxa essa porta.

## Decisão

O relatório da projeção entra como terceira espécie de `report_versions` (`report_kind = 'projection'`), e **não** como agregado paralelo.

**Por quê.** O que ele compartilha com o laudo já está construído e auditado: o trabalho `report.generate`, a conversão PDF/A validada pelo veraPDF, o armazenamento endereçado por conteúdo, a trilha de auditoria e o download por organização. Duplicar essa persistência duplicaria também a superfície de isolamento por organização — que é exatamente a que não deve existir em duas versões. A unicidade da tabela já é `(organization_id, appraisal_id, report_kind, revision)` desde a 010, então a projeção convive com o laudo do mesmo caso sem colidir com a revisão dele.

**O que ele não compartilha.** O ciclo de revisão. Submissão, aprovação, rejeição e a régua de conformidade o recusam, e a verificação pública nunca o alcança. A fronteira é dupla: o serviço a aplica, e a migração 066 a registra como restrição de banco — `report_kind <> 'projection' OR status IN ('generating','ready','failed','superseded')` — onde ela não depende de nenhum caminho de código estar correto.

**Precondições.** A projeção não exige vistoria (não afirma característica física do avaliando) nem a interseção A.10 já registrada (declara a ausência com a razão). Exige o que descreve: amostra congelada, execução concluída e a decisão de valor que veio dela.

## Consequências

- Uma quarta espécie de relatório continuaria a mexer em `isAppraisalReportKind` em todos os seus sítios. Se isso acontecer, a divisão certa deixa de ser "laudo × não-laudo" e passa a ser um traço por espécie — e esta ADR deve ser revisitada.
- O tipo `ReportKind` deixou de ser utilizável onde só laudo cabe. `appraisalReportKinds` nomeia esse subconjunto, e o compilador passa a exigir a distinção nos pontos que produzem verificação pública ou conformidade.
- Nenhuma figura é desenhada no DOCX nesta fatia. O dossiê gráfico e a dispersão da aderência são **declarados** — o motor publica os pontos e o workbench os desenha. Figura ausente e não declarada leria como figura inexistente, e é isso que a declaração evita.
