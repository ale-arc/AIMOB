# ADR 0043: suporte multivariado do avaliando na execução congelada

- Status: Accepted
- Data: 2026-12-10
- Issue: [#676](https://github.com/ale-arc/aimob-privado/issues/676)

## Contexto

A #676 pede, por avaliando, evidência de que a combinação das suas características é sustentada pela amostra mesmo quando cada uma está dentro da sua faixa individual: cobertura de categorias e combinações, faixas, alavancagem do ponto novo, vizinhança e envoltório convexo. A especificação foi escrita sobre a arquitetura cliente-servidor da #671; a edição atual é offline-first (ADR 0042), com núcleo Rust, SQLite e ponte IPC.

## Decisão

1. **Autoridade única: o resultado da execução.** O motor publica o bloco `support` dentro de cada projeção da regressão. Ele herda o selo, o hash, a imutabilidade e o isolamento por caso da execução congelada; não há tabela, artefato ou cache paralelo. Execução anterior não tem o bloco e é lida como ausência, sem recálculo retroativo.
2. **Contrato e política selados, separados do perfil normativo.** `assurance/contracts/multivariate_support/1.0.0.json` fixa admissão, padronização, tolerância numérica, limites de dimensão e blocos obrigatórios. A referência prática de alavancagem (`2p/n`, comparador estrito) fica em `assurance/policies/support-screening-policy/1.0.0.json`, extensão versionada da política estatística em documento próprio, para que sua versão não dependa da linhagem `statistical-policy` em curso. Os dois são conferidos pelo hash embutido e pelo manifesto a cada execução; divergência torna o suporte indisponível, nunca demonstrado.
3. **Semântica só declarada.** Dicotômicas, códigos alocados e ajustados e indicadoras derivadas são estados discretos: definem o estrato (combinação exata do avaliando) e nunca entram em distância. Entram na geometria apenas regressoras `quantitative` não derivadas; proxies e interações ficam fora com motivo. Sem metadado, a regressora fica fora; o núcleo repassa ao motor a escala (códigos e significados) e a derivação de cada variável.
4. **Geometria sem dependência nova.** Padronização por média e desvio-padrão (n − 1) do estrato, sobre as regressoras transformadas; vizinhança euclidiana (5 vizinhos, empate pela identidade, até cinco dimensões numéricas conforme a especificação); envoltório fechado de 1 a 3 dimensões por enumeração das facetas de suporte, com margem euclidiana com sinal. Degeneração, estrato vazio, dimensão constante, limite operacional e dimensão fora do contrato são indisponibilidades tipadas.
5. **Alavancagem do ponto novo** `h0 = x0'(X'X)^-1 x0` reutiliza a inversa do próprio ajuste e não é truncada; é distinta da diagonal hat dos elementos do treino.
6. **Anotação profissional no documento**, como o veredito de coerência: por execução, avaliando e bloco, ancorada no selo do resultado e no hash do suporte, com revisão e motivo. O laudo repassa o bloco congelado como memória (`support_memory`) e formata sem recalcular, ao fim da memória de cálculo (NBR 14653-2:2011, 10.1 k). Isso cria a montagem 3. A 2 e a 1 continuam congeladas e reconstruíveis, para que os laudos já selados sigam verificáveis. As anotações entram no laudo pela #752, numa revisão seguinte: a montagem 6 transcreve as do documento congelado da decisão cujo selo de resultado e hash de suporte coincidem com os da execução dela; a 5 e as anteriores continuam reconstruíveis.

## Consequências

- O hash do suporte exclui Y: mudar só a variável dependente não muda a identidade nem a geometria.
- Nenhum bloco altera amostra, modelo, valor adotado, grau, extrapolação normativa ou portões do laudo.
- O envoltório para em três dimensões e em 150 pontos distintos em 3D (400 em 1D/2D) por custo da enumeração, calculado uma vez por estrato e reaproveitado entre avaliandos da mesma execução; ampliar exige nova versão do contrato.
- A versão do motor não muda: o bloco declara contrato, política e a versão do crate do motor que o produziu.
