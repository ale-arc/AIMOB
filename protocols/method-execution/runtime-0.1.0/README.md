# Conformidade dos resultados do runtime reconstruído

`result-conformance.json` contém três resultados sintéticos produzidos pelo runtime Rust anterior a esta refatoração: regressão com dois avaliandos, busca de modelos e tratamento por fatores. A captura veio diretamente do JSONB persistido, conservando os lexemas numéricos e o `resultHash` original. Nenhum registro foi recalculado ou regravado.

Os vetores são consumidos pelos testes da interface dos métodos em `aimob-engine`, pelo reconhecimento com verificação de integridade em `aimob-runtime` e pelos schemas Effect em `packages/contracts`. Os testes também derivam instâncias inválidas (método incorreto, identidade duplicada, intervalo ausente sem motivo) e ausência legítima de intervalo. Extensões de evidência permanecem no JSON integral.

Esta pasta identifica a forma de transporte do runtime reconstruído, sem promover os contratos arquivados do predecessor. As capturas provam leitura estrutural e preservação de hashes; não são oráculos científicos, contrato de assurance, promessa de paridade ou homologação normativa.

`resultHash` sela o JSON integral do resultado. Não deve ser recalculado depois de normalizar uma struct tipada. O `inputHash` da execução sela o comando enfileirado; o `input_hash` interno pode selar a entrada específica do cálculo e não deve ser confundido com ele.
