# Glossário do toolchain

Este glossário registra termos de engenharia da migração do toolchain. O `CONTEXT.md` permanece reservado ao vocabulário do domínio de avaliações profissionais.

**Toolchain JavaScript oficial**

Conjunto de package manager, lockfile, execução de scripts e integração de CI que o projeto declara como caminho suportado. No AIMOB, a autoridade é o Bun; Node permanece um runtime de compatibilidade durante as ondas de migração.

**Onda 1**

Migração do package manager e da orquestração para Bun, sem trocar o runtime da API, o runner de testes, o bundler web ou os runtimes Python e PostgreSQL.

**Runtime Bun padrão**

Execução padrão da API sob Bun, promovida após os gates comparativos de compatibilidade, comportamento e operação.

**Lockfile único**

Regra de que somente `bun.lock` representa a resolução oficial das dependências JavaScript; o lockfile do gerenciador anterior não permanece como caminho concorrente após a validação da migração.

**Rollback oficial**

Caminho Node 24 reproduzível e temporário, ativado somente pelo overlay `compose.node-rollback.yaml` durante a estabilização do runtime Bun.
