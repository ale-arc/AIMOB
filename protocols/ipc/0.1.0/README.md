# Contrato de fio do IPC 0.1.0

`wire-fixtures.json` guarda, para cada comando Tauri que o cliente chama, os argumentos que ele envia e o JSON que o núcleo devolve. As duas pontas leem o mesmo arquivo, e uma mudança de forma em só um lado reprova antes de chegar à WebView.

## O que o arquivo tem

- `commands`: um registro por comando de `tauri::generate_handler!` (`invoke_handler()` em `apps/desktop/src-tauri/src/lib.rs`), com `args` (o objeto que o cliente passa a `invoke`) e `response` (a chave de `clientSchemas`, em `apps/web/src/client/types.ts`, que decodifica a resposta).
- `responses`: uma resposta real de cada chave, gravada na jornada offline (`apps/desktop/src-tauri/tests/desktop_ipc_integration.rs` e `tests/journey/factors.rs`).
- `variants`: outras formas válidas da mesma chave. Saem de amostras reais (execução de busca, de fatores, vistoria `not_performed`, campo de entrada `text`) e de uma sonda (`tests/wire/probe.rs`) que, por tipo Rust, gera uma variante com cada campo anulável em `null` e põe cada variante de enum no arquivo ao menos uma vez.
- `exceptions`: comandos registrados sem fixture, cada um com o motivo por escrito. Hoje vazia.

## Quem reprova o quê

- `cargo test -p aimob-desktop --test ipc_wire_contract`
  - Comando registrado no handler sem fixture nem exceção reprova; fixture de comando que não existe mais também.
  - Os `args` de cada comando passam pelo handler real no runtime de teste do Tauri: argumento que o comando não lê, ou que lê com outro nome, reprova.
- `cargo test -p aimob-desktop --test desktop_ipc_integration full_offline_journey` grava as respostas e as variantes e compara com o arquivo versionado. Mudar um DTO ou o conteúdo calculado reprova até regenerar. Também reprova se uma variante de enum declarada pelo serde não aparece em nenhuma fixture.
- `apps/web/src/client/wire-fixtures.test.ts` (em `bun run test`) decodifica `args` com `ipcCommands` (`apps/web/src/client/ipc-commands.ts`, a tabela de onde o `TauriClient` tira comandos e respostas) e `responses`/`variants` com `clientSchemas`, sempre com `onExcessProperty: 'error'`. Campo que o núcleo envia e o cliente não declara reprova, e campo obrigatório ausente também.

## Regenerar

Regenere quando mudar um DTO serializado, um comando ou seus parâmetros, ou algo que altere o conteúdo calculado (como `ASSEMBLY_VERSION`):

```powershell
$env:AIMOB_UPDATE_WIRE_FIXTURES = '1'; cargo test -p aimob-desktop --test desktop_ipc_integration full_offline_journey; Remove-Item Env:AIMOB_UPDATE_WIRE_FIXTURES
```

Depois, confira o diff, rode `cargo test -p aimob-desktop --test ipc_wire_contract` e `bun test apps/web/src/client/wire-fixtures.test.ts`. Regenerar duas vezes seguidas não produz diff. Quando o teste Rust reprova, a saída atual fica em `%TEMP%\aimob-wire-fixtures.actual.json`.

Um comando novo entra em três lugares: `generate_handler!`, `ipcCommands` e um `wire.command(...)` na jornada. Se não houver como exercitá-lo na jornada, ele vai para `EXCEPTIONS` em `tests/wire/mod.rs`, com o motivo.

## Sonda e pinos

A sonda só gera o que o tipo Rust aceita de volta, mas o tipo não conhece regras do domínio. Campos cuja forma depende de outro campo ficam fixos (`PINS`, em `tests/wire/mod.rs`), cada um com a regra que o justifica; a variação deles vem de amostras reais. Pino que deixou de ser usado reprova, para a lista não envelhecer.

## Normalização

A identidade de cada execução é trocada por substitutos estáveis da mesma forma, para o arquivo mudar só quando o contrato muda:

- UUIDs viram `00000000-0000-4000-8000-…`, e hashes SHA-256 viram uma sequência, inclusive dentro de caminhos. Um mesmo valor recebe sempre o mesmo substituto.
- Datas-hora RFC 3339 viram `2026-01-01T…`. Caminhos temporários viram `<tmp>/…`, e o teste de argumentos os troca por um diretório temporário real.
- `sizeBytes` vira `1`: DOCX e ZIP gerados variam alguns bytes entre execuções.
- Hashes de descritores versionados (objeto com `version` ou `…Version` e `sha256` ou `…Hash`) ficam intactos em todo o arquivo. Eles selam constantes de protocolo que o cliente compara literalmente.
