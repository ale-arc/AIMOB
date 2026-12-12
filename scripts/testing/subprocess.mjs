// Testes que sobem subprocesso (bun, git, o gate inteiro) não cabem no limite padrão do `bun test` (5 s):
// sob carga, com outras worktrees compilando Rust ou num runner Windows de poucos núcleos, um gate
// levou até 66 s (CI da main em dac8652c). Cada teste assim declara aqui o próprio limite, que vale
// acima de qualquer `--timeout` da linha de comando, e seus subprocessos morrem antes dele: a
// asserção ainda roda e mostra a saída, em vez de o bun:test abandonar o teste sem ela.
import { test } from 'bun:test';
import { AsyncLocalStorage } from 'node:async_hooks';
import { spawn, spawnSync } from 'node:child_process';

export const SUBPROCESS_TEST_TIMEOUT = 120000;
// Tempo que sobra, depois de matar o subprocesso, para o teste conferir o resultado.
const KILL_MARGIN = 5000;
// Prazo do teste em curso. Um teste pode subir vários subprocessos em sequência; cada um recebe só
// o que resta do prazo. O AsyncLocalStorage separa os prazos de testes simultâneos.
const deadlines = new AsyncLocalStorage();

function remaining() {
  const deadline = deadlines.getStore();
  if (deadline === undefined) throw new Error('Subprocesso fora de subprocessTest: o teste dependeria do limite padrão do bun test.');
  return Math.max(1, deadline - Date.now());
}

// `timeout` maior que o padrão serve a testes que sobem vários subprocessos longos em sequência.
function register(kind) {
  return (name, body, timeout = SUBPROCESS_TEST_TIMEOUT) => kind(name, () => deadlines.run(Date.now() + timeout - KILL_MARGIN, body), timeout);
}

export const subprocessTest = Object.assign(register(test), { concurrent: register(test.concurrent) });

export function runSync(command, args, options = {}) {
  return spawnSync(command, args, { encoding: 'utf8', ...options, timeout: remaining() });
}

// Versão assíncrona, para testes simultâneos (`subprocessTest.concurrent`) que passam quase todo o
// tempo esperando pelo subprocesso. `onStdout` recebe a saída acumulada a cada trecho novo, para o
// teste agir com o subprocesso ainda vivo.
export function runAsync(command, args, { onStdout, ...options } = {}) {
  const timeout = remaining();
  return new Promise((done, failed) => {
    const child = spawn(command, args, options);
    const output = { stdout: '', stderr: '' };
    child.stdout.on('data', chunk => {
      output.stdout += chunk;
      onStdout?.(output.stdout);
    });
    child.stderr.on('data', chunk => (output.stderr += chunk));
    const timer = setTimeout(() => child.kill(), timeout);
    child.on('error', error => {
      clearTimeout(timer);
      failed(error);
    });
    child.on('close', status => {
      clearTimeout(timer);
      done({ status, ...output });
    });
  });
}
