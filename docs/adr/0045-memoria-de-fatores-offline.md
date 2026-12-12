# ADR 0045: memória de tratamento por fatores na edição offline

- Status: Accepted; item 3 substituído pela [ADR 0051](0051-conclusao-profissional-na-vertical-de-fatores.md), que também registra a responsabilidade transcrita pela montagem `factor-evidence:1.1.0` (item 1)
- Data: 2026-12-10
- Issue: [#707](https://github.com/ale-arc/aimob-privado/issues/707)

## Contexto

A F5 da especificação urbana (#662) terminava numa memória documental do IC80 candidato e num domínio de adoção central, ambos sobre o servidor PostgreSQL. A edição offline ([ADR 0042](0042-arquitetura-offline-tauri-sqlite.md)) já tinha o IC80 selado (F5a), o plano documental das Tabelas 3 e 4 (F5b) e a conversão de magnitude (F5c), todos lidos sob demanda e nunca gravados. Faltava o registro que o avaliador guarda e entrega como evidência do tratamento.

## Decisão

1. **A memória é um rascunho de evidências, não um laudo.** A montagem `factor-evidence:1.0.0` tem estado único `evidence_draft` e transcreve o cálculo selado, o documento congelado, o plano, a conversão, os atos e recibos F4 que o escopo cita e a responsabilidade pendente. O renderizador do motor (`report::factor_document`) confere a montagem contra os próprios selos antes de compor qualquer byte e recusa estado, campo ou fato fora do publicado.
2. **Registro imutável e idempotente.** A tabela `factor_documents` (migração v6) guarda uma linha por chave de idempotência do caso, com o hash do comando, a montagem e o seu hash e o artefato DOCX endereçado por conteúdo. Mesma chave e mesmo comando devolvem a memória gravada; mesma chave com outro comando é conflito. Cada leitura recompõe o DOCX da montagem e compara com o SHA-256 registrado.
3. **Prontidão e adoção nunca liberam.** A prontidão lista o que falta (revisão atual, qualificação da família, fundamentação, precisão, adoção pontual e intervalar, responsabilidade, revisão independente e assinaturas) e fica sempre `blocked`. O domínio de adoção recusa preço/IP e arbitramento e, para valor de mercado central, responde bloqueado com os motivos, sem valor, intervalo de avaliação ou probabilidade.
4. **Sem conversão PDF/A própria.** A memória é DOCX; o PDF derivado da [ADR 0044](0044-pdf-do-laudo-por-conversor-local.md) vale para o laudo, não para ela.

## Consequências

- O backup leva os DOCX das memórias (lidos de `factor_documents` quando a tabela existe; pacotes anteriores à v6 não a têm).
- A montagem do laudo (v6) não muda: a memória tem montagem própria e não entra no laudo.
- Revisão, submissão e assinatura da memória ficam fora: dependem da conclusão profissional que a família estatística ainda não permite.
