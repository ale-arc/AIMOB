# ADR 0050: PDF/A do laudo renderizado no motor a partir da montagem

- Status: Proposed
- Data: 2026-12-11
- Issue: [#63](https://github.com/ale-arc/AIMOB/issues/63)
- Substitui em parte: [ADR 0044](0044-pdf-do-laudo-por-conversor-local.md) (itens 2 e 3; e o item 1 do adendo de PDF/A, se ele entrar pelo [#52](https://github.com/ale-arc/AIMOB/pull/52))

## Contexto

Pela [ADR 0044](0044-pdf-do-laudo-por-conversor-local.md), o PDF do laudo é derivado do DOCX por um conversor já instalado na máquina do avaliador, o Microsoft Word ou o LibreOffice. O PR [#52](https://github.com/ale-arc/AIMOB/pull/52), ainda aberto, estende esse caminho ao PDF/A e à validação pelo veraPDF, num adendo à mesma ADR. Isso traz três custos:

- **Sem conversor, não há PDF.** A máquina sem Word nem LibreOffice fica só com o DOCX. Com só o Word, o máximo é PDF/A-1b, e não o PDF/A-2b que a [ADR 0036](0036-fronteira-documental-rust-e-adapters-externos.md) pede.
- **Mesma entrada, resultados diferentes.** O resultado depende do programa e da versão instalados. O PDF muda de uma máquina para outra, e por isso a ADR 0044 registra o conversor em cada PDF.
- **Código de processo externo.** São automação COM do Word por PowerShell, perfil temporário do LibreOffice, tempo-limite e encerramento da árvore de processos. Em `aimob-core::report_pdf` são cerca de 1.200 linhas, e as dos conversores só rodam de verdade em testes `#[ignore]`.

O motor já gera o DOCX sem dependência externa, byte a byte determinístico, a partir de uma `ReportAssembly` selada. O vocabulário dessa montagem é pequeno: título, campos rotulados, seções, parágrafos, tabelas, gráficos PNG gerados pelo próprio motor (`report::chart`), enquadramento e apoio.

Medimos as alternativas em protótipos descartáveis com o mesmo laudo de teste: cabeçalho, parágrafo com caracteres especiais, tabela de 300 linhas e gráfico do motor.

| | krilla e layout próprio | Typst embutido |
|---|---|---|
| Código nosso | ~275 linhas de layout | ~100 linhas (modelo e integração) |
| Aumento do binário | ~3,8 MB, com duas fontes | ~37 MB com duas fontes; ~46 MB com as fontes do pacote |
| Crates novos para o `Cargo.lock` | 33 | ~356 |
| `cargo deny` | licenças e vulnerabilidades ok | 2 vulnerabilidades (RUSTSEC-2026-0194 e 0195, `quick-xml` 0.38) e 3 licenças fora da lista |
| Mesma entrada, mesmos bytes | sim | sim |
| PDF/A-2b | sim, recusado na geração se violado | sim |
| Tempo do laudo de teste | 38 ms | 80 ms |

Hoje o `aimob-desktop.exe` tem 29,2 MB.

As alternativas consideradas:

- **Manter os conversores (ADR 0044).** Recusada. Mantém os três custos acima.
- **Typst embutido.** Recusada. A tipografia é excelente, mas o binário passaria a ter mais que o dobro do tamanho, com centenas de crates, vulnerabilidades abertas e exceções de licença.
- **Gerar o PDF no web (pdfmake ou equivalente).** Recusada. A ADR 0036 põe a geração documental no Rust, e o web fala só com a interface `AimobClient`.
- **`pdf-rs/pdf`.** Recusada. Lê e altera PDFs existentes; a escrita é declarada experimental, e não há layout nem PDF/A.
- **krilla, com um layout próprio para o vocabulário da montagem.** Escolhida. O krilla é a camada que o próprio Typst usa para gravar PDF: subconjunto de fontes, imagens e PDF/A com validação na geração. O layout que ele não tem é pequeno, porque o vocabulário da montagem é pequeno.

## Decisão

1. **O PDF nasce da montagem, não do DOCX.** `aimob-engine::report` ganha um renderizador de PDF ao lado de `render_docx`, com a mesma `ReportAssembly` selada como entrada. O DOCX continua sendo o artefato canônico. O PDF é a segunda renderização da mesma montagem, vinculada ao laudo pelo hash dessa montagem e pelo hash do DOCX.
2. **Puro e determinístico, como o DOCX.** O renderizador não faz IO, não lê relógio e não consulta fontes do sistema. O identificador do documento deriva do hash da montagem, e a data dos metadados é a da montagem. A mesma montagem dá os mesmos bytes, e um teste de contrato cobra isso, como já acontece com o DOCX.
3. **PDF/A-2b sempre.** O krilla gera com o validador PDF/A-2b ligado e recusa o que violaria a norma. Exemplo achado no protótipo: imagem com interpolação. O renderizador nunca entrega PDF que não seja PDF/A-2b.
4. **Layout próprio, restrito ao vocabulário da montagem.** Título, campos rotulados, seções, parágrafos com quebra de linha, tabelas com borda que quebram entre páginas repetindo o cabeçalho, figuras com legenda e rodapé "página / total". O título de seção fica sempre na mesma página que o bloco seguinte. Palavra mais larga que a coluna é quebrada. O layout não promete paridade visual com o DOCX aberto no Word: promete o mesmo conteúdo, na mesma ordem.
5. **Fontes embutidas e abertas.** A família é a Carlito (SIL OFL 1.1), que tem as mesmas métricas da Calibri usada no DOCX. Regular e negrito ficam embutidas no binário, com o texto da licença distribuído junto. Nenhuma fonte do sistema entra no PDF.
6. **O que sai.** Saem a porta `PdfConverter`, os adaptadores do Word e do LibreOffice, a detecção de conversores e a geração de PDF/A por conversor. A interface deixa de explicar a falta de conversor: o PDF fica sempre disponível.
7. **O que fica da ADR 0044 e do adendo do #52.** Ficam a tabela `report_pdfs`, o armazenamento endereçado por conteúdo, o backup e a validação pelo veraPDF instalado. O veraPDF passa a validar o PDF do motor e continua sendo evidência externa opcional: sem ele, o resultado é `não validado`. O executor de processo limitado fica só para o veraPDF.
8. **PDFs já gerados continuam válidos.** As linhas de `report_pdfs` geradas por conversor continuam legíveis e rotuladas com o conversor e a versão que tiverem. O PDF novo registra o renderizador como `aimob-engine` com a versão do layout. O renderizador entra na identidade do registro, como o conversor entrava.
9. **Dependências.** `krilla` e `skrifa` com versão fixa, no `aimob-engine`. Precisam de ajuste no `deny.toml`: o `base64` 0.22 seria uma terceira versão no grafo, e o `miniz_oxide` 0.8, que já vem pelo Tauri, passa a vir também pelo `png` do krilla.

## Consequências

- Todo avaliador gera o PDF/A-2b, com ou sem Office instalado.
- O PDF passa a ser reproduzível: regenerado da montagem, dá os mesmos bytes e pode ser conferido como o DOCX.
- O binário cresce cerca de 4 MB, contando as duas fontes.
- A tipografia é a do nosso layout, não a do Word. Não há hifenização nem justificação, e a largura do texto é medida pelos avanços da fonte, sem kerning.
- O layout passa a ser código nosso, com testes próprios: quebra de página da tabela, título junto do bloco seguinte, palavra longa e paginação.
- Itens da ADR 0044 superados: 2 (conversor já instalado) e 3 (processo externo limitado, que fica só para o veraPDF). Do adendo do #52, se entrar, fica superado o item 1 (geração de PDF/A pelos conversores). Os demais continuam valendo.
