# ADR 0008: política estatística como dado verificado

- Status: Accepted
- Data: 2026-08-11
- Escopo: AIMOB Urbano, limiares estatísticos do motor de inferência

## Contexto

O motor aplicava limiares de classificação e alerta hardcoded (outlier |t|≥2, Cook > 4/n, VIF < 10, correlação 0,80, p 0,05, banda Durbin-Watson 1,5–2,5, linhas de referência DFFITS/DFBETAS), enquanto os limiares normativos (Tabelas 1/2/5, Anexo A.2) vinham de perfil verificado por hash. O contrato de assurance ainda trazia duplicatas divergentes e um critério sem qualquer base (`minR2: 0.60`).

Esses limiares práticos não são prescritos pela NBR 14653-2 — são prática estatística consagrada. Migrá-los para o perfil normativo oficial exigiria `referenceId` fabricado, atribuindo à norma o que a norma não prescreve. Mantê-los em código os deixaria invisíveis ao contrato e fora de qualquer linhagem.

A decisão foi tomada em sessão humana síncrona na issue [Decidir a fonte única dos limiares estatísticos](https://github.com/ale-arc/aimob-privado/issues/90).

## Decisão

1. **Norma e prática vivem em documentos de linhagens distintas.** O que a NBR prescreve permanece no perfil normativo, com `referenceId` citando a cláusula. O que é prática consagrada vive no **perfil de política estatística** (`assurance/policies/statistical-policy/<versão>.json`), versionado e verificado por hash, com cada entrada declarando valor e proveniência na literatura (Cook 1977, Tukey, etc.). Nenhum documento atribui à norma o que ela não prescreve.
2. **A fronteira política × motor**: limiar que classifica, alerta ou sinaliza → política; constante matemática (Sturges = log₂10) ou guarda computacional transparente (teto de termos do White, cujo pulo já é reportado via `execution_status`) → motor, documentada em código.
3. **A política participa da identidade da execução.** A ref da política entra no comando e no `inputHash`; o resultado registra a política aplicada; o compilador ganha drift check de política, na camada definida pela ADR 0006/issue #87.
4. **Nenhum gate automático de qualidade sem base normativa.** `minR2` foi removido sem substituto: R² é reportado, e o julgamento é profissional. As `tolerances` do contrato de assurance passam a significar exclusivamente tolerâncias numéricas de comparação dos casos dourados.
5. **Política personalizada é permitida por princípio**, com a mesma maquinaria dos perfis normativos custom (documento verificável, classificação própria, "não normativa", nunca claim oficial). A versão 1.0.0 nasce única; o mecanismo custom é extensão futura sem decisão nova.

## Consequências

- Os valores atuais dos limiares permanecem na 1.0.0 — mudou a fonte e a auditabilidade, não os números.
- O congelamento do `contractHash` 1.0.0 real (ADR 0007) fica destravado: o conteúdo de `tolerances` está definido.
- O espelho TS `normative-rules.ts` deixa de ser módulo de produção e passa ao espaço de teste como implementação independente do cheque dourado dual-runtime.
- Alterar um limiar de prática passa a ser mudança material versionada com linhagem — visível em qualquer manifesto de evidências que referencie a política.
