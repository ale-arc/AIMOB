# ADR 0009: lacuna registrada no manifesto de migrações

- Status: Accepted
- Data: 2026-08-13
- Escopo: runner de migrações do banco (`infra/database/run-migrations.sh`)

## Contexto

A numeração das migrações pula da 035 para a 037 — a 036 nunca existiu no histórico do git. O validador do runner exigia contiguidade estrita (1..N) e abortava com "Migration manifest is not contiguous at 037_linear_studies.sql (expected version 36)" antes de aplicar qualquer migração: nenhum banco novo subia via compose, e a verificação de rascunhos contra Postgres era impossível a partir de um volume limpo ([#159](https://github.com/ale-arc/aimob-privado/issues/159)). Ao mesmo tempo, bancos existentes já registraram no ledger (`aimob_internal.schema_migrations`) as versões 037 em diante com seus nomes de arquivo e checksums atuais.

Três formas foram consideradas:

1. **Renumerar 037→036 … 051→050.** Invalida nomes e checksums já registrados; exigiria migração de ledger em todos os bancos existentes e reescreveria a identidade de migrações já aplicadas.
2. **Introduzir uma 036 no-op documentada.** Bancos limpos ficariam contíguos, mas bancos existentes (ledger com máximo acima de 36) nunca a aplicariam — o runner só aplica versões acima do máximo registrado — e continuariam reprovando na contagem; exigiria backfill fabricado no ledger, registrando como histórico algo que não aconteceu.
3. **Tolerância a lacunas registradas.** O runner declara explicitamente as versões ausentes, e a validação do manifesto e a verificação do ledger computam contiguidade módulo essas lacunas.

## Decisão

A versão de uma migração é identidade imutável: nunca renumerar, nunca reutilizar. Adotamos a forma 3 — a lacuna da 036 fica registrada em `AIMOB_MANIFEST_GAPS` no próprio runner, que passa a:

1. Aceitar o manifesto quando as únicas descontinuidades são as lacunas registradas, e derivar a versão corrente da versão mais alta do manifesto (hoje 51), não mais da contagem de arquivos.
2. Recusar qualquer arquivo futuro numerado numa versão reservada como lacuna.
3. Verificar o ledger com a contagem esperada `máximo − lacunas registradas abaixo do máximo`, conferindo também que o prefixo de cada nome de arquivo registrado bate com a versão registrada.
4. Registrar lacunas novas (se algum dia acontecerem) apenas acompanhadas de atualização deste ADR.

## Consequências

- Bancos limpos voltam a subir pelo compose sem intervenção manual, e o runner reporta a versão corrente 51.
- Bancos existentes com 037+ no ledger permanecem válidos sem qualquer migração de ledger: nomes, checksums e versões registradas ficam intactos.
- A versão reportada pelo runner deixa de coincidir com a contagem de arquivos do manifesto (50 arquivos, versão 51).
- A versão 036 fica permanentemente reservada; um arquivo `036_*.sql` é recusado pelo validador.
