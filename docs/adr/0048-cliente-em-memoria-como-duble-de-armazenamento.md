# ADR 0048: O cliente em memória é um dublê de armazenamento, sem regras de domínio

- Status: Accepted
- Data: 2026-12-11
- Issues: [#760](https://github.com/ale-arc/aimob-privado/issues/760), [#809](https://github.com/ale-arc/aimob-privado/issues/809)

## Contexto

A interface fala com o núcleo por `AimobClient`. Há duas implementações: `TauriClient`, que chama o núcleo Rust pelo IPC no aplicativo, e `MemoryAimobClient` (`apps/web/src/client/memory-client.ts`), que substitui o núcleo nos testes de UI. O aplicativo usa só o `TauriClient`.

O cliente em memória chegou a reimplementar regras do núcleo com semântica diferente: a justificativa mínima da importação, a prontidão do laudo, a recusa de versão em fonte retirada. Teste de UI verde contra ele não dizia nada sobre o desktop. A #760 (PR #766) removeu essas regras e pôs o cliente sob o mesmo schema estrito com que o `TauriClient` decodifica o núcleo. A #809 (PR #821) acrescentou um contrato de comportamento que roda contra os dois clientes.

Mesmo assim o arquivo passou de 618 para 1167 linhas em dois meses, porque cada fatia nova acrescenta métodos ao `AimobClient`. Faltava registrar o que o cliente em memória pode e não pode fazer, para que essa decisão não se perca a cada fatia.

As alternativas consideradas:

- **Respostas estáticas tiradas das fixtures do Rust**, como a #760 pedia originalmente. Recusada: os testes de UI criam, editam e versionam avaliações dentro do teste, e respostas fixas com ids fixos não sustentam esse fluxo.
- **Testes de UI contra o núcleo real**, compilado para WebAssembly ou atrás de um servidor de teste. Recusada por ora: o núcleo depende de SQLite e do sistema de arquivos, e o custo de levá-lo ao ambiente de teste da UI não se paga diante do teste de fumaça do aplicativo empacotado, que já exercita o caminho real.
- **Manter um dublê com estado, limitado a armazenamento.** Escolhida; é o que o código já faz desde o #766.

## Decisão

1. **O cliente em memória simula só armazenamento.** Ele guarda e devolve o que recebeu, gera ids e hashes no formato do núcleo (64 dígitos hexadecimais minúsculos) e conhece três semânticas de armazenamento: revisão otimista, `not_found` e `conflict`. Nada além disso.
2. **Nenhuma regra de domínio.** Validação, cálculo, enquadramento, prontidão e qualquer recusa que dependa de regra normativa moram no núcleo e são testados lá. O cliente em memória não as reproduz, nem de forma simplificada.
3. **Sem motor, cálculo não produz resultado.** `runMethod` (regressão e busca de modelos) grava uma execução `failed`, sem resultado, porque a execução falha também é um registro que a interface precisa mostrar. Os métodos de fatores, de leitura derivada e de adoção (homogeneização, saneamento, intervalo, plano documental, conversão, documento de fatores, curva de resposta, base de adoção, entre outros) lançam `AimobClientError` com código `unavailable`. O teste que precisa de um resultado o declara por `overrides`, e assim a resposta do núcleo fica visível no próprio teste.
4. **Toda resposta passa pelo schema do fio.** `memory-client.contract.test.ts` decodifica cada resposta com `clientSchemas`, estrito, o mesmo que o `TauriClient` aplica ao núcleo. Um método novo do `AimobClient` entra nesse mapa na mesma fatia que o cria.
5. **O comportamento comum fica num contrato só.** Casos que valem para os dois clientes ficam em `client/contract/cases.ts`; o cliente em memória os roda em `bun run test`, e o `TauriClient` do aplicativo empacotado em `bun run test:e2e`.

## Consequências

- Teste de UI verde significa que a interface lida corretamente com respostas que o núcleo poderia ter dado. Não significa que o núcleo as daria naquele caso: isso é papel dos testes do núcleo e do teste de fumaça.
- Cada método novo do `AimobClient` custa um método no cliente em memória: armazenamento simples ou `unavailable` com `overrides`. O arquivo continua crescendo com a API, e esse é o custo aceito.
- Na revisão, uma regra de domínio no cliente em memória é motivo de recusa, mesmo que deixe um teste de UI mais curto. O teste declara a resposta por `overrides`.
- O mapa de schemas do teste de contrato é exaustivo (`Record<keyof AimobClient, … | null>`), e o compilador cobra o item 4: um método sem entrada reprova o `bun run typecheck`. `null` marca o método que, no cliente em memória, não dá resposta a conferir, e o teste comprova que ele não dá mesmo.
