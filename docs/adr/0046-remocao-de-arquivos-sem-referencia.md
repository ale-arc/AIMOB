# ADR 0046: Remoção dos arquivos que nenhum registro referencia

- Status: Accepted
- Data: 2026-12-11
- Issue: [#792](https://github.com/ale-arc/aimob-privado/issues/792)

## Contexto

Excluir uma avaliação apagava as linhas em cascata, mas nenhum arquivo de `blobs/sha256/`. Evidências, DOCX do laudo, PDFs derivados e memórias de fatores ficavam no computador sem acesso pelo aplicativo e fora do backup, que coleta os blobs a partir das tabelas. Os arquivos podem conter dados da avaliação, e o disco crescia sem limite.

O dono escolheu remover os arquivos (opção b da triagem). Ficavam três cuidados:

- o armazenamento é endereçado por conteúdo, então o mesmo arquivo pode servir a outra avaliação, ou ao snapshot de evidência de uma fonte de fatores da organização, que sobrevive ao caso citado;
- o aplicativo pode cair entre o commit no banco e a remoção;
- o arquivo é gravado antes da linha que o referencia, e as operações do desktop rodam em paralelo.

## Decisão

1. **Referência é qualquer menção ao resumo.** O conjunto de referências não enumera tabelas: reúne todo resumo SHA-256 (64 caracteres hexadecimais minúsculos) escrito em qualquer coluna de texto de qualquer tabela (`AppraisalStore::referenced_digests`). Um arquivo só é apagado quando o resumo dele não aparece em lugar nenhum. Uma tabela nova protege os próprios arquivos sem mudança no coletor. Hashes que não são de arquivo (de documento, de montagem) só fazem guardar mais, nunca menos.
2. **Varredura depois do commit e na abertura.** `AppraisalService::sweep_orphan_blobs` lista `blobs/sha256/` e remove o que não tem referência. Roda depois de `delete_appraisal`, já com a exclusão gravada; se a varredura falhar, a exclusão não é desfeita nem relatada como falha. Também roda quando o desktop abre os dados, o que recolhe o que uma queda deixou para trás.
3. **Trava entre gravar e varrer.** O serviço tem um `RwLock`. Quem grava um arquivo e o registro que o cita (evidência, DOCX do laudo, PDF derivado, memória de fatores) segura a parte compartilhada pelos dois passos (`store_blob_then`). A varredura segura a parte exclusiva. Assim ela nunca vê um arquivo recém-gravado antes da linha que o referencia, nem apaga um conteúdo que outra gravação acabou de reaproveitar.
4. **Só arquivos bem-formados.** `BlobStore::list` reconhece apenas nomes `<resumo>.<extensão permitida>`. Temporários de uma gravação em curso nunca entram na varredura.

## Consequências

- O diálogo de exclusão avisa que os arquivos sem uso por outra avaliação também saem do computador.
- A varredura lê o banco inteiro a cada exclusão. Para a base local de um avaliador isso cabe; se o volume crescer muito, o coletor pode passar a consultar só as colunas que guardam artefatos.
- A restauração de backup continua com a própria limpeza dos arquivos que o pacote não traz, já existente.
- Temporários abandonados por uma queda durante a gravação continuam fora da varredura.
