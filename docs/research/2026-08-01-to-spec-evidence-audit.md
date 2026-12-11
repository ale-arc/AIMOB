# Auditoria de evidências para especificação — AIMOB Urbano Homologável

**Data:** 2026-08-01
**Escopo:** mapa GitHub Issue #1 e decisões relacionadas nas Issues #2-#5.
**Corpus efetivamente usado:** `CONTEXT.md`, ADRs 0001-0004 e `docs/research/2026-08-01-professional-appraisal-aggregate-evidence.md`.

## Limite da auditoria

Esta é uma auditoria curta e estritamente local. Notas de pesquisa anteriores ausentes do checkout, textos normativos, páginas externas e outros artefatos não foram procurados nem usados como prova. As Issues #1-#5 foram usadas somente como contexto decisório já fornecido nesta sessão; as referências verificáveis abaixo apontam para arquivos e linhas presentes no checkout.

Consequentemente, este documento confirma o que a especificação deve preservar segundo o modelo de domínio e as decisões aceitas, mas não revalida de forma independente o conteúdo integral da NBR 14653, a cobertura factual do programa de referência ou requisitos legais externos.

## Parecer executivo

O repositório já contém decisões suficientes para especificar a fundação de governança, o agregado profissional e os gates de uma primeira vertical homologável. A especificação não deve reabrir essas decisões (`CONTEXT.md:5-23`; `docs/adr/0003-professional-appraisal-aggregate.md:19-34`; `docs/adr/0004-method-homologability-evidence.md:19-79`).

Ainda não há base local suficiente para uma especificação integral e sem pendências de todas as ondas. Permanecem lacunas genuínas sobre contratos concretos por método, integração profissional, migração do modelo atual e parâmetros operacionais. Além disso, o estado atual descrito pela nota de pesquisa não prova homologação (`docs/adr/0003-professional-appraisal-aggregate.md:178-182`; `docs/adr/0004-method-homologability-evidence.md:198-209`; `docs/adr/0004-method-homologability-evidence.md:223-227`).

## Restrições confirmadas que a especificação deve preservar

| Restrição | Consequência para a especificação | Referências |
|---|---|---|
| A promessa normativa deve ter fonte, edição, perfil, escopo e estado explícitos; evidência ausente bloqueia a promessa. | Não aceitar alegação genérica de conformidade nem perfil `custom` como homologado. | `CONTEXT.md:5-23`; `docs/adr/0001-normative-claim-taxonomy-and-profile-governance.md:15-36` |
| Homologabilidade é derivada para uma combinação exata de produto, build, método, perfil normativo e ambiente. | A unidade de fechamento deve ser um `AssuranceProfile`; resultado de outro escopo não pode ser herdado. | `docs/adr/0004-method-homologability-evidence.md:19-38` |
| Cada método exige contrato próprio com pré-condições, diagnósticos, política de inaplicabilidade, oráculos, tolerâncias, determinismo e bloqueadores. | “Executou sem erro” não é critério de aceitação; tolerâncias devem ser definidas antes da campanha. | `docs/adr/0004-method-homologability-evidence.md:42-57` |
| O fechamento exige evidências de produto, método, segurança/isolamento e serviço de liberação. | Ausência, rejeição ou expiração em qualquer classe deve falhar de forma fechada. | `docs/adr/0004-method-homologability-evidence.md:61-120`; `docs/adr/0004-method-homologability-evidence.md:124-150` |
| Homologabilidade, aprovação institucional, liberação operacional, alegação pública e ciclo de vida são dimensões distintas. | Aprovação não libera automaticamente; liberação não autoriza automaticamente alegação. | `CONTEXT.md:19-23`; `docs/adr/0004-method-homologability-evidence.md:124-181` |
| Produção, revisão profissional, aprovação institucional e liberação operacional são responsabilidades segregadas. | Cada ato deve registrar ator, capacidade, decisão, data e evidência; autoaprovação implícita é inválida. | `docs/adr/0004-method-homologability-evidence.md:154-161` |
| `AppraisalCase` é o dossiê; `ProfessionalAppraisal` é a unidade de conclusão por avaliando estável. | Resultado, decisão, laudo, revisão e assinatura devem apontar para o mesmo avaliando e para evidências exatas. | `CONTEXT.md:36-47`; `docs/adr/0003-professional-appraisal-aggregate.md:19-34`; `docs/adr/0003-professional-appraisal-aggregate.md:65-114` |
| A conclusão profissional exige manifesto imutável e não admite seleção implícita de “primeiro” ou “mais recente”. | A especificação deve definir identidade estável, hashes, supersessão e os fatos mínimos de fechamento. | `docs/adr/0003-professional-appraisal-aggregate.md:118-146` |
| Inspeção é fato: realizada, dispensada justificadamente ou não realizada. | Relatório e conformidade devem derivar do mesmo estado e nunca inventar vistoria. | `CONTEXT.md:39-43`; `docs/research/2026-08-01-professional-appraisal-aggregate-evidence.md:36-51` |
| Paridade com um programa de referência é equivalência profissional observável, não identidade interna nem conformidade normativa. | São permitidas implementações alternativas; não copiar código, identidade ou formatos proprietários. | `CONTEXT.md:27-32` |
| A evolução ocorre em ondas P0, O1 linear, O2 Parte 2, O3 não linear, O4 DEA/redes e O5 simulação/K-means/PCA. | Cada onda precisa de gate próprio; fechar uma onda não homologa as seguintes. | decisão interna de ondas (não publicada) |
| Evidência e histórico são imutáveis, com linhagem, expiração, revogação e supersessão explícitas. | Atualização silenciosa de prova ou reutilização após mudança material deve bloquear o fechamento. | `docs/adr/0001-normative-claim-taxonomy-and-profile-governance.md:31-36`; `docs/adr/0004-method-homologability-evidence.md:61-79`; `docs/adr/0004-method-homologability-evidence.md:165-181` |

## Decisões já fechadas

1. **Taxonomia da promessa normativa:** os níveis e a governança de fontes são os definidos na ADR 0001 (`docs/adr/0001-normative-claim-taxonomy-and-profile-governance.md:15-36`).
2. **Definição de paridade e sequência macro:** LP-01 a LP-09 e as ondas P0-O5 são o contrato de planejamento vigente (decisão interna de ondas, não publicada).
3. **Agregado profissional:** um `ProfessionalAppraisal` por avaliando, dentro de `AppraisalCase`, com `ConclusionManifest` imutável (`docs/adr/0003-professional-appraisal-aggregate.md:19-34`; `docs/adr/0003-professional-appraisal-aggregate.md:83-146`).
4. **Contrato de homologação:** `AssuranceProfile`, `MethodAssuranceContract`, manifesto/matriz de evidência e decisão fail-closed (`docs/adr/0004-method-homologability-evidence.md:19-79`; `docs/adr/0004-method-homologability-evidence.md:124-150`).
5. **Separação dos atos:** homologabilidade técnica, aprovação, liberação e alegação permanecem decisões independentes e auditáveis (`docs/adr/0004-method-homologability-evidence.md:154-181`).
6. **Estado corrente não equivale ao estado-alvo:** os contratos atuais são compatibilidade de transição, não prova da nova homologação (`docs/adr/0003-professional-appraisal-aggregate.md:161-165`; `docs/adr/0004-method-homologability-evidence.md:198-209`).

## Lacunas ainda genuínas

| Lacuna | Decisão ou evidência ainda necessária | Referências |
|---|---|---|
| Matriz normativa detalhada | Traduzir, a partir das fontes normativas autorizadas, obrigações por cláusula, aplicabilidade e evidência. O conteúdo necessário não está neste corpus local. | `CONTEXT.md:5-11`; `docs/adr/0001-normative-claim-taxonomy-and-profile-governance.md:15-36` |
| Contratos concretos por método | Fixar datasets/oráculos, métricas, tolerâncias, determinismo, diagnósticos e política de `skip`/`not_applicable` para cada método. | `docs/adr/0004-method-homologability-evidence.md:42-57`; `docs/adr/0004-method-homologability-evidence.md:223-227` |
| Integração profissional | Definir identidade e registro profissional, assinatura, ART/RRT quando aplicável, dispensa e validação. | `docs/adr/0003-professional-appraisal-aggregate.md:83-114`; `docs/adr/0003-professional-appraisal-aggregate.md:178-182`; `docs/research/2026-08-01-professional-appraisal-aggregate-evidence.md:93-101` |
| Arquitetura e migração | Definir módulos, APIs, ownership, eventos e migração dos contratos atuais para os agregados das ADRs 0003 e 0004. | `docs/adr/0003-professional-appraisal-aggregate.md:161-182`; `docs/adr/0004-method-homologability-evidence.md:198-209`; `docs/adr/0004-method-homologability-evidence.md:223-227` |
| Ordem interna dos métodos | Ordenar os métodos dentro de O2 e, se necessário, dentro de O4 e O5. A sequência entre ondas está fechada; a sequência interna não. | decisão interna de ondas (não publicada) |
| Metas operacionais | Fixar SLA/SLO, limites, RPO, RTO, retenção, restauração, observabilidade e suporte por ambiente de liberação. | `docs/adr/0004-method-homologability-evidence.md:83-120`; `docs/adr/0004-method-homologability-evidence.md:165-181` |
| Evidência primária preservada | Incorporar ao processo artefatos autorizados, versionados e verificáveis para NBR e comparação com o programa de referência. O checkout auditado não contém as notas/fontes necessárias para reconfirmação. | `CONTEXT.md:51-55` |

## Débitos de implementação já conhecidos — não são decisões abertas

A nota de pesquisa disponível registra os seguintes desvios que a especificação deve converter em requisitos e testes:

- não há identidade estável do avaliando propagada até resultado e laudo; designação e seleção implícita ainda aparecem no fluxo (`docs/research/2026-08-01-professional-appraisal-aggregate-evidence.md:36-43`; `docs/research/2026-08-01-professional-appraisal-aggregate-evidence.md:55-89`);
- relatório, decisão, revisão e assinatura ainda não formam uma conclusão profissional única e imutável (`docs/research/2026-08-01-professional-appraisal-aggregate-evidence.md:67-101`);
- a proveniência dos candidatos e os vínculos entre avaliando, execução, resultado e versão de laudo precisam ser explícitos (`docs/research/2026-08-01-professional-appraisal-aggregate-evidence.md:55-89`; `docs/research/2026-08-01-professional-appraisal-aggregate-evidence.md:111-141`);
- aprovação normativa atual não equivale a aprovação profissional, liberação ou alegação (`docs/research/2026-08-01-professional-appraisal-aggregate-evidence.md:93-107`; `docs/adr/0004-method-homologability-evidence.md:124-181`);
- o arquivo de pesquisa não prova conformidade normativa, assinatura válida, ART/RRT, homologação nem paridade completa (`docs/research/2026-08-01-professional-appraisal-aggregate-evidence.md:158-163`).

## Contradições e precedência

| Contradição ou tensão | Resolução obrigatória | Referências |
|---|---|---|
| ADR 0001 aproxima aprovação institucional e liberação; ADR 0004 as separa. | Prevalece a ADR 0004, posterior e específica. | `docs/adr/0001-normative-claim-taxonomy-and-profile-governance.md:15-23`; `docs/adr/0004-method-homologability-evidence.md:154-181` |
| O domínio aceita vários avaliandos, mas o estado descrito na pesquisa ainda usa seleções por posição, designação ou recência. | Prevalece a ADR 0003: identidade estável e um `ProfessionalAppraisal` por avaliando. | `docs/research/2026-08-01-professional-appraisal-aggregate-evidence.md:36-43`; `docs/research/2026-08-01-professional-appraisal-aggregate-evidence.md:55-89`; `docs/adr/0003-professional-appraisal-aggregate.md:118-146` |
| O modelo atual de garantia possui estados persistidos, mas a ADR 0004 exige fechamento derivado e atos separados. | Estados legados não podem ser reinterpretados como homologação nova. | `docs/adr/0004-method-homologability-evidence.md:198-209` |
| O relatório pode representar revisão/assinatura manual, enquanto o agregado-alvo exige evidência ligada ao manifesto. | A especificação deve separar revisão, assinatura, aprovação e liberação, todos referenciando a conclusão exata. | `docs/research/2026-08-01-professional-appraisal-aggregate-evidence.md:77-101`; `docs/adr/0003-professional-appraisal-aggregate.md:83-146` |
| O mapa busca uma especificação “sem pendências”, mas as lacunas listadas acima ainda alteram critérios de aceitação e arquitetura. | É possível fechar P0 + O1 e a fundação; a especificação integral das ondas posteriores deve manter essas lacunas como decisões bloqueantes, sem inventar respostas. | `docs/adr/0004-method-homologability-evidence.md:223-227` |

## Resultado para a próxima especificação

A conversão segura do mapa deve:

1. congelar as restrições e decisões acima;
2. especificar primeiro a fundação, P0 e O1;
3. transformar os débitos conhecidos em critérios de aceitação verificáveis;
4. manter as lacunas genuínas como bloqueadores nomeados, com decisão exigida antes da respectiva onda; e
5. proibir alegação de conformidade, homologação ou paridade até o fechamento independente do `AssuranceProfile` exato.

O corpus local sustenta esse recorte. Não sustenta afirmar que o AIMOB atual já é homologável, que toda obrigação normativa foi mapeada ou que há paridade completa com o programa de referência.

## Uso posterior pela `to-spec`

Depois desta auditoria, o usuário confirmou os seams da arquitetura e autorizou a síntese sem novas entrevistas. A especificação publicada transformou arquitetura, ordem interna das ondas, integração profissional, migração e parâmetros operacionais em decisões de produto. Essas decisões tornam o roadmap executável, mas não substituem a matriz normativa licenciada, os contratos concretos, casos dourados, oráculos, tolerâncias e pareceres que continuam sendo evidências obrigatórias no gate de cada `AssuranceProfile`.
