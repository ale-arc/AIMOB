# ADR 0044: PDF do laudo derivado do DOCX por conversor local já instalado

- Status: Accepted; itens 2 e 3 substituídos pela [ADR 0050](0050-pdf-do-laudo-renderizado-no-motor.md) quando ela for aceita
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
