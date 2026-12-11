# ADR 0044: PDF do laudo derivado do DOCX por conversor local já instalado

- Status: Accepted
- Data: 2026-12-10
- Issue: [#746](https://github.com/ale-arc/aimob-privado/issues/746)

## Contexto

A [ADR 0042](0042-arquitetura-offline-tauri-sqlite.md) adiou a conversão PDF/A, que na arquitetura anterior dependia de Gotenberg/LibreOffice em container. O avaliador entrega o laudo em PDF e, até aqui, exportava o DOCX à mão, sem vínculo entre o PDF entregue e o laudo imutável registrado.

## Decisão

1. **O DOCX continua o artefato canônico.** O PDF é derivado: nasce do DOCX lido e verificado (selo, SHA-256 e invariantes OPC), fica no armazenamento endereçado por conteúdo e é vinculado ao laudo pela tabela `report_pdfs` (migração v5) com `report_id`, hash do DOCX, hash e tamanho do PDF, conversor, versão do conversor e data. Gerá-lo não cria versão de montagem, não altera o DOCX nem o selo.
2. **Conversor já instalado, nunca embutido nem baixado.** `aimob-core::report_pdf` define a porta `PdfConverter` e dois adaptadores: Microsoft Word (automação COM por Windows PowerShell, preferido no Windows) e LibreOffice (`soffice --headless --convert-to pdf`, com perfil de usuário temporário). A detecção só lê registro, sistema de arquivos e versão. Sem conversor, a interface mostra o motivo e o laudo fica em DOCX.
3. **Processo externo limitado.** Cada conversão roda fora da thread da interface, num diretório temporário próprio removido ao final, com tempo-limite de 120 s. Esgotado o prazo, a árvore do processo é encerrada; no Word, também a instância que o próprio script abriu (identificada pelo PID), nunca um Word que o avaliador já tinha aberto.
4. **Testes sem conversor instalado.** Os adaptadores são testados com um executor de processos dublê; o executor real, com o próprio binário de teste como executável falso. A conversão real fica em testes `#[ignore]` que avisam e saem quando o programa não existe.

## Consequências

- O backup leva os PDFs derivados (lidos de `report_pdfs` quando a tabela existe; pacotes anteriores à v5 não a têm).
- PDF/A, assinatura digital e validação veraPDF continuam fora: o PDF é fiel ao DOCX e rotulado como derivado, não é evidência de validação PDF/A.
- A fidelidade visual depende do conversor e da versão instalados; por isso ambos ficam registrados em cada PDF.

## Adendo: PDF/A e veraPDF (2026-12-11)

- Issue: [ale-arc/AIMOB#48](https://github.com/ale-arc/AIMOB/issues/48), que implementa a especificação [ale-arc/AIMOB#18](https://github.com/ale-arc/AIMOB/issues/18).

O PDF/A e a validação veraPDF entram, no mesmo padrão desta ADR: **detectados, nunca embutidos nem baixados.** O PDF derivado acima não muda; "Gerar PDF/A" é uma ação ao lado dele.

1. **Geração pelos mesmos conversores.** O LibreOffice exporta PDF/A-2b (`writer_pdf_Export` com `SelectPdfVersion=2`). O Word só chega ao PDF/A-1b (`ExportAsFixedFormat` com `UseISO19005_1`), e o rótulo diz a parte exata. Com os dois, vale o LibreOffice. Sem nenhum, a ação fica indisponível com o motivo, e a interface indica o LibreOffice para quem precisa do 2b.
2. **Validação pelo veraPDF instalado.** A detecção procura o Java (`JAVA_HOME`, `PATH` e as chaves `JavaSoft` do registro) e o lançador do veraPDF (pastas de instalação e `PATH`), e lê a versão por `--version`. O Java encontrado é passado ao lançador por `JAVA_HOME` e `JAVACMD`. O veraPDF roda como processo externo limitado, com as guardas do item 3: diretório temporário próprio, tempo-limite de 120 s e encerramento da árvore de processos. A flavour é a da parte declarada (`1b` ou `2b`) e o relatório sai em JSON.
3. **O veredito exige duas testemunhas concordes.** Código 0 com relatório conforme é `conforme`; código 1 com relatório não conforme é `reprovado`. Qualquer outro caso (outro código, relatório ilegível, tempo esgotado) é erro e não grava nada: nunca vira veredito. Sem veraPDF ou sem Java, o resultado é `não validado`.
4. **Evidência no registro.** A migração v8 acrescenta a `report_pdfs` a parte e o nível declarados, o validador e sua versão, o resultado e o hash e tamanho do relatório JSON do veraPDF, guardado como blob endereçado por conteúdo (`sha256/<hash>.json`). Uma restrição na última coluna amarra as combinações válidas. Linhas anteriores ficam com essas colunas nulas e são lidas como não PDF/A, sem reprocessamento.
5. **Rótulos.** Só o `conforme` é apresentado como PDF/A ("PDF/A-2b validado pelo veraPDF"). O reprovado fica registrado com o relatório anexo e o rótulo "reprovado na validação PDF/A", nunca como PDF/A. O não validado diz "PDF/A declarado pelo conversor, não validado".
6. **Backup.** O pacote leva os relatórios de validação quando a coluna existe; pacotes anteriores à v8 continuam sendo restaurados.

Ficam fora o pós-processamento pelo Ghostscript, cuja única política que garante conformidade descarta recursos e fere a fidelidade ao DOCX, e a assinatura ICP-Brasil, que tem decisão própria. A consequência "PDF/A e validação veraPDF continuam fora" acima fica superada por este adendo; a assinatura digital continua fora.
