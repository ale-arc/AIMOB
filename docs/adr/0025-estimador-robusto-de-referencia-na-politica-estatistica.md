# ADR 0025: estimador robusto de referência na política estatística

- Status: Accepted
- Data: 2026-08-27
- Escopo: AIMOB Urbano, política estatística, contrato de assurance e inferência robusta do motor de regressão

## Contexto

A implementação do bloco de inferência robusta ([#127](https://github.com/ale-arc/aimob-privado/issues/127)) elegeu a matriz HC3 como estimador de referência: é a divergência de conclusão de significância sob HC3 (em relação à inferência clássica nos itens 5 e 6 da Tabela 1 da NBR 14653-2) que leva o bloco paralelo ao status `manual`. Pela [ADR 0024](0024-pendencias-do-motor-na-regua-do-laudo.md), essa condição é uma pendência do motor com impacto de laudo que exige justificativa profissional explícita na régua de conformidade documental.

A [ADR 0008](0008-politica-estatistica-como-dado-verificado.md) estabeleceu a fronteira de governança:
- Limiar que classifica, alerta ou sinaliza $\rightarrow$ política estatística verificada por hash;
- Constante matemática ou guarda computacional transparente $\rightarrow$ motor, documentada em código.

O estimador robusto de referência não é um limiar numérico escalar simples (como $|t| \ge 2$ ou Cook $> 4/n$), mas sim a seleção de qual matriz de covariância heterocedástica lê o mesmo ajuste para governar o disparo de um alerta metodológico. Tratava-se de zona cinzenta levantada na issue [#311](https://github.com/ale-arc/aimob-privado/issues/311) que demandava deliberação formal de arquitetura.

## Decisão

1. **O estimador de referência pertence ao perfil de política estatística.**
   A escolha de qual matriz arbitra a divergência e dispara o estado `manual` fundamenta-se na literatura econométrica (MacKinnon & White, 1985; Long & Ervin, 2000, para a correção mais conservadora em pequenas amostras) e governa um alerta metodológico. Portanto, reside no perfil de política estatística (`assurance/policies/statistical-policy/`), sob a chave `robustInferenceReference`.

2. **Delimitação do que migra.**
   A política declara estritamente o `referenceCovarianceType` (ex.: `"HC3"`) e sua proveniência bibliográfica. A geração do espectro completo de matrizes (HC0, HC1, HC2, HC3) e a referência distribucional (`use_t: true` para amostras finitas) permanecem sendo contrato e capacidade estrutural de evidência do motor.

3. **Flexibilidade para políticas personalizadas.**
   Seguindo o princípio da ADR 0008, políticas personalizadas (não normativas) podem eleger outro estimador (ex.: HC2) como referência de alerta. Essa customização é selada por hash e registrada na identidade da execução, sem autorizar claim oficial de conformidade normativa.

4. **Linhagem e transição sem reescrita de perfis publicados.**
   - A inclusão da chave cria a versão `1.1.0` da política estatística (`assurance/policies/statistical-policy/1.1.0.json`), encadeada no manifesto imutável de assurance.
   - A versão `1.0.0` permanece imutável e preservada no histórico. Execuções gravadas sob a 1.0.0 continuam reproduzíveis e determinísticas (o motor mantém o fallback histórico para `HC3` quando a política omitir o campo).
   - O contrato de assurance do método linear avança para versão `1.1.0` apontando para a nova política por hash.

## Alternativas consideradas e recusadas

- **Manter o estimador fixado como constante no código do motor:**
  Ocultaria a proveniência da escolha metodológica da cadeia auditável de evidências e violaria a diretriz da ADR 0008 de que critérios de alerta baseados em prática consagrada devem ser dados verificados.
- **Migrar todo o pacote de matrizes e parâmetros distribucionais para a política:**
  A disponibilidade dos estimadores HC0–HC3 e o uso da distribuição t são garantias algorítmicas de evidência e precisão matemática do motor, e não limiares decisórios.
- **Reescrever o arquivo JSON da política 1.0.0:**
  Reescrita de perfil publicado que fundamentou execuções históricas é expressamente proibida pelas regras de integridade do AIMOB (`CONTEXT.md` e ADR 0008).

## Consequências

- O perfil de política estatística avança para a versão `1.1.0` com a proveniência de MacKinnon & White (1985) e Long & Ervin (2000).
- O contrato de assurance `direct_comparative_linear` sobe para a versão `1.1.0`, com atualização correspondente de casos dourados e invariantes.
- O motor de inferência (`aimob_analytics`) passa a ler o estimador de referência da política referenciada no comando de execução, mantendo compatibilidade com execuções históricas.
