# Contrato de fio do IPC 0.1.0

`wire-fixtures.json` guarda, para cada comando Tauri que o cliente chama, os argumentos que ele envia e o JSON que o núcleo devolve. As duas pontas leem o mesmo arquivo, e uma mudança de forma em só um lado reprova antes de chegar à WebView.

## O que o arquivo tem

- `commands`: um registro por comando de `tauri::generate_handler!` (`invoke_handler()` em `apps/desktop/src-tauri/src/lib.rs`), com `args` (o objeto que o cliente passa a `invoke`) e `response` (a chave de `clientSchemas`, em `apps/web/src/client/types.ts`, que decodifica a resposta).
- `responses`: uma resposta real de cada chave, gravada na jornada offline (`apps/desktop/src-tauri/tests/desktop_ipc_integration.rs` e `tests/journey/factors.rs`). `decisions` lista a adoção do caso de fatores, que não leva enquadramento: a da regressão já está inteira em `decision`, e a lista só acrescenta o envelope do item.
- `variants`: outras formas válidas da mesma chave. Saem de amostras reais (execução de busca, de fatores, vistoria `not_performed`, campo de entrada `text`) e de uma sonda (`tests/wire/probe.rs`) que, por tipo Rust, gera uma variante com cada campo anulável em `null` e põe cada variante de enum no arquivo ao menos uma vez. Cada variante guarda só o que acrescenta (veja [Amostras mínimas](#amostras-mínimas)).
- `exceptions`: comandos registrados sem fixture, cada um com o motivo por escrito. Hoje vazia.

`wire-coverage.json` lista, por chave e campo, as variantes de enum e os `null` que as fixtures mostram. Ele sai da mesma regeneração, com um campo por linha, e separa os braços de uma união (`.data<kind=cub>.rows[].unitCost.state`). Ficam de fora as chaves gravadas sem sonda (`wire.record`, para tipos que o Rust só serializa) e o interior de JSON bruto: ali só o diff de `responses` mostra uma perda.

## Quem reprova o quê

- `cargo test -p aimob-desktop --test integration ipc_wire_contract`
  - Comando registrado no handler sem fixture nem exceção reprova; fixture de comando que não existe mais também.
  - Os `args` de cada comando passam pelo handler real no runtime de teste do Tauri: argumento que o comando não lê, ou que lê com outro nome, reprova.
- `cargo test -p aimob-desktop --test integration full_offline_journey` grava as respostas e as variantes e compara com o arquivo versionado. Mudar um DTO ou o conteúdo calculado reprova até regenerar. Também reprova se uma variante de enum declarada pelo serde não aparece em nenhuma fixture, ou se uma variante listada em `wire-coverage.json` deixou de aparecer. Neste caso reprova até ao regenerar: se a variante saiu do contrato de propósito, apague-a da lista à mão e regenere.
- `apps/web/src/client/wire-fixtures.test.ts` (em `bun run test`) decodifica `args` com `ipcCommands` (`apps/web/src/client/ipc-commands.ts`, a tabela de onde o `TauriClient` tira comandos e respostas) e `responses`/`variants` com `clientSchemas`, sempre com `onExcessProperty: 'error'`. Campo que o núcleo envia e o cliente não declara reprova, e campo obrigatório ausente também.

## Regenerar

Regenere quando mudar um DTO serializado, um comando ou seus parâmetros, ou algo que altere o conteúdo calculado (como `ASSEMBLY_VERSION`):

```powershell
$env:AIMOB_UPDATE_WIRE_FIXTURES = '1'; cargo test -p aimob-desktop --test integration full_offline_journey; Remove-Item Env:AIMOB_UPDATE_WIRE_FIXTURES
```

Depois, confira o diff, rode `cargo test -p aimob-desktop --test integration ipc_wire_contract` e `bun test apps/web/src/client/wire-fixtures.test.ts`. Regenerar duas vezes seguidas não produz diff. Quando o teste Rust reprova, a saída atual fica em `%TEMP%\aimob-wire-fixtures.actual.json` e `%TEMP%\aimob-wire-coverage.actual.json`; se o motivo é uma variante perdida, a mensagem a nomeia e nada é gravado.

Um comando novo entra em três lugares: `generate_handler!`, `ipcCommands` e um `wire.command(...)` na jornada. Se não houver como exercitá-lo na jornada, ele vai para `EXCEPTIONS` em `tests/wire/mod.rs`, com o motivo.

## Amostras mínimas

A sonda parte da amostra inteira, e cada variante dela nasceria com uma cópia do caso. Antes de gravar, `tests/wire/minimal.rs` compara o que cada variante mostra com a resposta e as variantes anteriores: descarta a que não mostra nada novo e, nas outras, omite, anula ou esvazia o que já apareceu, enquanto o tipo Rust aceitar. "O que mostra" (`tests/wire/shape.rs`) é o tipo de cada valor, a variante de cada enum e os campos de cada objeto, sempre ao lado das variantes de enum dos objetos que o contêm. JSON bruto (`serde_json::Value`, como o `result` de uma execução) não tem forma no Rust: fica inteiro, uma vez por conteúdo.

Por isso uma amostra nova em `add_variants` pode levar o documento completo: só entra no arquivo o que ela traz de novo. As variantes servem para decodificar; um teste que precise de um caso com conteúdo usa `responses`, que fica como o núcleo a enviou. A exceção é `landDecisions`: a resposta da jornada é uma lista vazia, e a tela do evolutivo lê a primeira variante.

## Sonda e pinos

A sonda só gera o que o tipo Rust aceita de volta, mas o tipo não conhece regras do domínio. Campos cuja forma depende de outro campo ficam fixos (`PINS`, em `tests/wire/mod.rs`), cada um com a regra que o justifica; a variação deles vem de amostras reais. Pino que deixou de ser usado reprova, para a lista não envelhecer.

## Normalização

A identidade de cada execução é trocada por substitutos estáveis da mesma forma, para o arquivo mudar só quando o contrato muda:

- Cada chave do arquivo numera os seus substitutos: um valor novo numa chave não muda os das outras, e dois PRs que mexem em chaves diferentes não conflitam por numeração. `responses` e `variants` da mesma chave seguem uma numeração só, primeiro a resposta; os `args` de cada comando têm a sua.
- UUIDs viram `<prefixo>-0000-4000-8000-…`, e hashes SHA-256 viram o prefixo seguido de uma sequência, inclusive dentro de caminhos. O prefixo são oito dígitos derivados do nome da chave. Dentro da chave, um mesmo valor recebe sempre o mesmo substituto; entre chaves, recebe substitutos diferentes, salvo os ids ligados e os hashes de protocolo abaixo.
- Um id que um teste precise reconhecer em duas chaves é ligado na jornada com `wire.link("nome", id)` e fica igual em todo o arquivo. Hoje são o da avaliação e o do avaliando: `FramingPanel.test.tsx` abre `execution` dentro de `appraisal`.
- Datas-hora RFC 3339 viram `2026-01-01T…`, numeradas por chave e sem prefixo: duas chaves podem mostrar a mesma. Caminhos temporários viram `<tmp>/…`, e o teste de argumentos os troca por um diretório temporário real.
- `sizeBytes` vira `1`: DOCX e ZIP gerados variam alguns bytes entre execuções.
- Hashes de descritores versionados (objeto com `version` ou `…Version` e `sha256` ou `…Hash`) ficam intactos em todo o arquivo. Eles selam constantes de protocolo que o cliente compara literalmente.
