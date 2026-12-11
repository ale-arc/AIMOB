# Bun como autoridade incremental do toolchain JavaScript

O AIMOB adotará o Bun 1.4.0 como autoridade de instalação, lockfile, orquestração e runtime da aplicação JavaScript, com workspaces no `package.json`, `bun.lock`, linker isolado e `bun ci` nos caminhos reproduzíveis. Depois da prova comparativa da primeira onda, a API passa a executar sob Bun por padrão; Vitest e Vite ainda mantêm Node 24 nos estágios de build e CI até suas ondas próprias, enquanto TypeScript, ESLint, Python, PostgreSQL, Docker, Nginx, LibreOffice e veraPDF permanecem.

Essa separação reduz o acoplamento sem transformar simultaneamente runtime, testes e bundler. O custo aceito é manter Node como suporte temporário dos CLIs ainda não migrados; a API e os scripts operacionais já usam Bun explicitamente.

O último estágio do Dockerfile da API é o runtime Bun. Durante a estabilização, o alvo `node-runtime` e o overlay opt-in `compose.node-rollback.yaml` preservam rollback explícito; eles serão removidos quando as ondas seguintes repetirem os gates de banco, saúde, encerramento e smoke comparativo.
