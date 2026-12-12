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
   Atualização de 2026-12-11 ([#72](https://github.com/ale-arc/AIMOB/issues/72)): nos dois casos a varredura roda numa thread própria (`AppraisalService::request_orphan_sweep`). `delete_appraisal` devolve assim que a exclusão está gravada, e a abertura do desktop pede a varredura depois de montar o estado, sem esperar por ela. Roda uma varredura por vez; pedidos que chegam durante uma varredura agendam no máximo mais uma. A falha vai para o log, e a próxima exclusão ou abertura tenta de novo. A garantia do item 3 não muda: a thread toma a parte exclusiva da trava como antes, só não segura o comando que pediu. Como a varredura agora pode cruzar um backup, a exportação segura a parte compartilhada da trava e a restauração, que grava os arquivos antes de trocar o banco que os cita, a parte exclusiva. `sweep_orphan_blobs` continua disponível, síncrona, para testes e medição; `wait_for_orphan_sweep` espera a varredura em segundo plano terminar.
   Atualização de 2026-12-11 ([#110](https://github.com/ale-arc/AIMOB/issues/110)): a abertura pede a varredura quando a página da janela termina de carregar (`on_page_load` do Tauri, evento `Finished`), não no `setup`, que pode rodar antes de a janela aparecer; recarregar a página não repete o pedido. As funções livres `backup::export_backup` e `backup::restore_backup` são `pub(crate)`: a única entrada pública são os métodos do serviço, que tomam a trava. Fechar o aplicativo pode cortar a varredura no meio; ela só apaga o que nenhum registro cita, e a próxima termina o trabalho.
3. **Trava entre gravar e varrer.** O serviço tem um `RwLock`. Quem grava um arquivo e o registro que o cita (evidência, DOCX do laudo, PDF derivado, memória de fatores) segura a parte compartilhada pelos dois passos (`store_blob_then`). A varredura segura a parte exclusiva. Assim ela nunca vê um arquivo recém-gravado antes da linha que o referencia, nem apaga um conteúdo que outra gravação acabou de reaproveitar.
4. **Só arquivos bem-formados.** `BlobStore::list` reconhece apenas nomes `<resumo>.<extensão permitida>`. Temporários de uma gravação em curso nunca entram na varredura.

## Consequências

- O diálogo de exclusão avisa que os arquivos sem uso por outra avaliação também saem do computador.
- A varredura lê o banco inteiro a cada exclusão. Para a base local de um avaliador isso cabe; se o volume crescer muito, o coletor pode passar a consultar só as colunas que guardam artefatos. Atualização ([#27](https://github.com/ale-arc/AIMOB/issues/27)): medida num banco de 203 MiB (1000 avaliações com 10 revisões e amostra de 150 dados cada, 3000 evidências), a varredura leva 1,3 s, metade lendo o SQLite e metade procurando resumos; com 300 avaliações (64 MiB), 0,5 s. O tempo cresce na proporção do banco, e esse porte fica muito acima do acervo local de um avaliador. A consulta não mudou: restringir às colunas de artefato tiraria a garantia do item 1, de que uma tabela nova protege os próprios arquivos. A medição fica em `crates/aimob-core/tests/blob_sweep_measurement.rs`, ignorada por padrão.
- A restauração de backup continua com a própria limpeza dos arquivos que o pacote não traz, já existente.
- Temporários abandonados por uma queda durante a gravação continuam fora da varredura. Atualização ([#27](https://github.com/ale-arc/AIMOB/issues/27)): a abertura do desktop, antes de qualquer gravação, remove de `blobs/sha256/` os temporários com mais de 24 horas sem modificação (`LocalFsBlobStore::collect_abandoned_temporaries`). Temporário é todo arquivo cujo nome não é de blob, a mesma regra do item 4. O limiar de idade protege a gravação em curso de outro AIMOB aberto ao mesmo tempo. Uma falha de remoção fica no log e não impede a abertura.
