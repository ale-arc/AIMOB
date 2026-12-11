# ADR 0024: pendências do motor na régua de conformidade do laudo

- Status: Accepted
- Data: 2026-08-27
- Escopo: AIMOB Urbano, régua de conformidade do laudo, portão de submissão e alertas do motor de regressão

## Contexto

A régua de conformidade do laudo (`apps/api/src/reports/report-compliance.ts` e `apps/web/src/features/reports/ReportPanel.tsx`) monta suas entradas a partir de um conjunto estruturado de verificações do processo, vistoria, evidências e requisitos formais de laudo (NBR 14653-1 e NBR 14653-2). Ela avalia cada entrada como automática (`met` ou `blocked`) ou manual (`manual`), exigindo para toda entrada manual uma justificativa profissional fundamentada (com no mínimo 20 caracteres não brancos) antes de liberar a submissão do laudo.

Até aqui, a régua de conformidade lia do resultado da execução apenas o estado de enquadramento de precisão da nota da Tabela 5 (`precision.unclassified`). Outros dois alertas cruciais apurados pelo motor de inferência permaneciam restritos ao painel visual de regressão, sem alcançar o portão de submissão do laudo:
1. **Retransformação sob heterocedasticidade** ([#126](https://github.com/ale-arc/aimob-privado/issues/126)): quando a retransformação por correção de média (smearing de Duan ou half-variance) é aplicada sobre um modelo cujos resíduos transformados reprovam os testes de Breusch-Pagan ou White, gerando um diagnóstico `retransformation` com status `manual` sob a teoria de Manning (1998).
2. **Divergência de conclusão da inferência robusta** ([#127](https://github.com/ale-arc/aimob-privado/issues/127)): quando a conclusão de significância dos regressores ou do modelo global sob a matriz de covariância robusta HC3 diverge da conclusão clássica de Mínimos Quadrados nos itens 5 e 6 da Tabela 1, gerando o bloco paralelo `robust_inference` com status `manual`.

O bloco `robust_inference` não é família de diagnóstico do contrato de assurance do método (ADR 0007), pois não constitui portão fail-closed de cálculo do método, mas sim evidência de sensibilidade. Sem uma decisão formal de arquitetura, havia o risco de silenciar essas pendências metodológicas na entrega do laudo ou, no outro extremo, converter cegamente qualquer diagnóstico do motor em entrave burocrático na régua documental.

A decisão foi tomada em sessão síncrona de wayfinding (grilling + domain modeling) na issue [Decidir se a pendência que o motor apura entra na régua de conformidade do laudo](https://github.com/ale-arc/aimob-privado/issues/310).

## Decisão

1. **Whitelist declarada e tipada de pendências com impacto de laudo.**
   Nem todo diagnóstico do motor é promovido a portão de submissão do laudo. A régua de conformidade adota uma lista fechada de famílias de alertas metodológicos cuja ocorrência impõe manifestação técnica formal do avaliador para sustentação do laudo:
   - `precision.unclassified` (Nota da Tabela 5 / item 9.2.3 da NBR 14653-2);
   - `run.retransformation` (Retransformação sob heterocedasticidade, Manning 1998 / NBR 14653-2 item 9.2.1);
   - `run.robust-inference` (Divergência de conclusão de significância sob matriz robusta HC3 / NBR 14653-2 Tabela 1 itens 5 e 6).
   Diagnósticos informativos internos e anomalias numéricas tratadas como valores indisponíveis pelo contrato de indisponibilidade (ADR 0008 / #89) não criam pendência de submissão.

2. **Separação estrita entre o Portão do Método e o Portão do Laudo.**
   O portão do método (ADR 0007 / `requiredDiagnostics`) opera no nível da execução matemática e falha alto caso pré-condições ou diagnósticos obrigatórios sejam violados. O portão do laudo opera na régua de conformidade documental (`buildCompliance`), integrando evidências multidisciplinares (vistoria, mercado, método e sensibilidade). O bloco `robust_inference` permanece como evidência paralela fora de `requiredDiagnostics`, e sua chegada ao laudo ocorre exclusivamente pela projeção estruturada no `ReviewState` da régua.

3. **Inspeção tipada no `ReviewState` e chaves canônicas.**
   O `ReviewState.run` expõe as propriedades tipadas do resultado da execução (conforme o schema neutro da ADR 0022). A função `buildCompliance()` projeta condicionalmente as entradas com chaves padronizadas:
   - `run.retransformation` com status `manual` e evidências `model-run:<id>:retransformation:manual` e `diagnostic:retransformation:heteroscedastic`;
   - `run.robust-inference` com status `manual` e evidências `model-run:<id>:robust-inference:manual` e `covariance:HC3:significance-divergence`.

4. **Persistência das justificativas no contexto do laudo (`ReportProfessionalContext`).**
   O `reportProfessionalContextSchema` em `@aimob/contracts` passa a declarar os campos tipados opcionais `retransformationJustification?: string` e `robustInferenceJustification?: string` (com limite de 2000 caracteres, exigindo mínimo de 20 caracteres não brancos quando a pendência estiver ativa). Isso assegura autosave das justificativas no rascunho do laudo.

5. **Avaliação dinâmica por execução corrente.**
   A exigência de justificativa é avaliada dinamicamente contra a execução vinculada ao laudo no momento da conferência. Se uma reexecução sanar a condição (ex.: resíduos homocedásticos ou significância robusta sem divergência), a entrada é automaticamente omitida da régua e a submissão é liberada sem bloqueio. Se a pendência persistir, a justificativa previamente redigida pelo avaliador permanece acessível no rascunho para revisão.

6. **Não retroatividade para execuções históricas.**
   Execuções congeladas no banco sob protocolos e versões anteriores do motor onde esses campos não existiam são tratadas como sem pendência ativa na régua. Em obediência aos princípios do AIMOB (`CONTEXT.md`), ausência de declaração histórica não se converte em pendência inventada nem em bloqueio retrospectivo de dados já selados.

## Alternativas consideradas e recusadas

- **Genérico automático para todo `status: "manual"` do motor:**
  Acoplaria o laudo a detalhes internos e operacionais do motor, criando risco de bloqueios administrativos artificiais em execuções matematicamente válidas.
- **Reabsorção de `robust_inference` no contrato de assurance (`diagnostics`):**
  Recusada pela #127 e pela ADR 0007, pois forçaria a inferência robusta a agir como portão de cálculo do método, quando a norma NBR 14653-2 prescreve o enquadramento estritamente sobre a inferência clássica.
- **Invariante estrito de descarte compulsório de justificativa na reexecução:**
  Destruiria o texto de rascunho do avaliador a cada ajuste de amostra, prejudicando a usabilidade sem ganho de integridade, visto que a submissão sempre valida o estado no momento do envio.

## Consequências

- A régua de conformidade do laudo passa a auditar e cobrar justificativa profissional para retransformação enviesada sob heterocedasticidade e para divergências de sensibilidade robusta HC3.
- `reportProfessionalContextSchema` em `@aimob/contracts` e a interface de submissão em `apps/api` e `apps/web` passam a suportar formalmente as novas justificativas.
- Dois tickets de implementação são derivados desta decisão:
  1. Integração das pendências do motor na régua de conformidade do laudo (contratos, `report-compliance.ts`, API e UI do laudo).
  2. Correção da lista estática de diagnósticos no painel de regressão (`apps/web`), garantindo a renderização visual do diagnóstico de retransformação.
