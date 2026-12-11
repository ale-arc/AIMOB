# ADR 0047: `bun lint` no lugar do ESLint, Bun canary e TypeScript 7

- Status: Accepted
- Data: 2026-12-11
- Complementa: [ADR 0020](0020-bun-como-toolchain-javascript-incremental.md)

## Contexto

A [ADR 0020](0020-bun-como-toolchain-javascript-incremental.md) fez do Bun a autoridade de instalação, lockfile e runtime, e manteve ESLint e TypeScript. O lint de JS/TS dependia de seis pacotes (`eslint`, `@eslint/js`, `typescript-eslint`, `eslint-plugin-react-hooks`, `eslint-plugin-react-refresh`, `globals`) e de um `eslint.config.js`. O Bun 1.5 em canary trouxe o `bun lint`, que roda nativamente o recomendado do ESLint, o typescript-eslint e as regras do React Compiler (`react-hooks`). O TypeScript 7 (compilador nativo) saiu estável.

## Decisão

1. **`bun lint` é o linter de JS/TS.** A configuração mora na seção `[lint]` do `bunfig.toml`: os padrões do Bun (ESLint recomendado, typescript-eslint recomendado, regras de hooks) e, em cima deles, as regras que o `eslint.config.js` pedia (`consistent-type-imports`, `no-unused-vars` com `^_`, o preset de hooks do React Compiler e `only-export-components` em `apps/web/src`). O `eslint.config.js` e os seis pacotes saem.
2. **O Bun fica fixado num canary.** `packageManager` e `engines.bun` apontam para o build exato (`1.5.0-canary.1+a3a0123c9`). Trocar de build é uma mudança deliberada, validada com `bun run verify:local`, e não um `bun upgrade` silencioso.
3. **O TypeScript passa para 7.** Os `@types/*` entram só pelo campo `types` de cada `tsconfig` (o padrão agora é `[]`), e `esModuleInterop` sai do `tsconfig.base.json`, porque foi removido.
4. **O script `lint` chama o `bun lint` diretamente.** Quando há um script `lint` no `package.json`, `bun lint` o executa em vez do linter; um script com outro nome que chame `bun lint` volta ao `lint`. Atualização: o `bun lint --no-script` roda o linter mesmo com o script presente, e o `js:lint` usa essa flag para o gate rodar o lint de JS separado do de Rust.

## Consequências

- O lint de JS/TS cai para dezenas de milissegundos e não precisa mais de plugins em JavaScript.
- O `bun lint` segue o ESLint 10, mais novo que o ESLint 9 que usávamos; regras novas do recomendado (como `preserve-caught-error`) passam a valer.
- Um canary pode trazer regressões. Se uma delas bloquear o trabalho, volte ao último Bun estável e use o `bun lint` dele quando existir, ou reinstale o ESLint a partir desta ADR. Quando o Bun 1.5 sair estável, troque o pin para ele.
