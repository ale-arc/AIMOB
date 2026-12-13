# Carlito: origem dos arquivos

Fontes do PDF/A-2b do laudo (ADR 0050), embutidas no binário por `aimob-engine::report::pdf`. A Carlito tem as mesmas métricas da Calibri usada no DOCX.

- Licença: SIL Open Font License 1.1, texto integral em [`OFL.txt`](OFL.txt), que acompanha a distribuição do AIMOB.
- Origem: repositório upstream da Google Fonts, pasta `ofl/carlito`, no commit [`605c9f29dd5770762bd7ee8ea8ac4ae7664b2b7b`](https://github.com/google/fonts/tree/605c9f29dd5770762bd7ee8ea8ac4ae7664b2b7b/ofl/carlito) (2026-11-04).
- Baixados sem modificação em 2026-12-13, pela URL `https://raw.githubusercontent.com/google/fonts/605c9f29dd5770762bd7ee8ea8ac4ae7664b2b7b/ofl/carlito/<arquivo>`. O blob git de cada arquivo confere com o do upstream.

| Arquivo | Bytes | SHA-256 |
|---|---|---|
| `Carlito-Regular.ttf` | 628032 | `f6418f708baede9789daef5d458c0f53d2a888af9820e8062934e504fedc6595` |
| `Carlito-Bold.ttf` | 682468 | `bb5d20f79b82599ec72983597437373a80f2d2085fa91fc144fd74e876a594db` |
| `OFL.txt` | 4424 | `58402f82a7c332a700294988fe7554fbb0a63a8d27ccc1ee3bbc640311990a00` |

Para conferir: `sha256sum crates/aimob-engine/assets/fonts/carlito/*`. Trocar um arquivo muda os bytes dos PDFs gerados: exige subir `PDF_LAYOUT_VERSION`.
