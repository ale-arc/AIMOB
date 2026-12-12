# Padrões de código

Lido na revisão (skill `code-review`). Aqui só entra o que pede julgamento: uma regra que um lint, um teste ou um tipo consegue conferir vira essa conferência, não uma linha neste arquivo.

- **Cada regra no seu módulo.** O cálculo mora no `aimob-engine`, e a regra de domínio e a conferência de selo, no `aimob-core`. O `apps/web` mostra o que eles publicam. A tela pode dar uma leitura imediata de um rascunho ainda em edição, como o desvio do valor digitado; o resultado que entra num registro vem do núcleo.
- **Valor indisponível leva o motivo**, como define "Indisponibilidade numérica do motor" no `CONTEXT.md`. A tela mostra o motivo publicado; um texto genérico só serve quando o PR diz por que o motor não publica um.
- **Contrato publicado muda por versão nova.** Perfil normativo e migração publicados nunca mudam no lugar. Nos demais contratos, uma forma serializada que já saiu numa versão liberada ganha outra versão, e a antiga continua legível. Se ela nunca foi liberada e foi editada no lugar, o PR diz isso e o que acontece com os registros locais que a usam.
- **O dublê só armazena.** Regra de domínio no `MemoryAimobClient` é violação, mesmo que encurte um teste de tela: o teste declara a resposta do núcleo por `overrides` ([ADR 0048](docs/adr/0048-cliente-em-memoria-como-duble-de-armazenamento.md)).
- **Termo do `CONTEXT.md`.** Nome de tipo, texto de tela e mensagem de erro usam o termo de lá. Um conceito novo entra no arquivo no mesmo PR.
- **A recusa nomeia o registro.** Um erro sobre um item diz qual item e qual motivo, para a pessoa saber onde agir.
