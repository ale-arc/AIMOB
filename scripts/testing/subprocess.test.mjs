import { test } from 'bun:test';
import assert from 'node:assert/strict';
import { runAsync, runSync, subprocessTest } from './subprocess.mjs';

const echo = ['-e', 'console.log("saída"); console.error("erro"); process.exit(3)'];

test('subprocesso fora de subprocessTest é recusado, sem subir nada', () => {
  assert.throws(() => runSync(process.execPath, echo), /fora de subprocessTest/);
  assert.throws(() => runAsync(process.execPath, echo), /fora de subprocessTest/);
});

subprocessTest('runSync devolve código de saída e as duas saídas', () => {
  const result = runSync(process.execPath, echo);
  assert.equal(result.status, 3);
  assert.equal(result.stdout.trim(), 'saída');
  assert.equal(result.stderr.trim(), 'erro');
});

subprocessTest.concurrent('runAsync devolve código de saída e as duas saídas', async () => {
  const result = await runAsync(process.execPath, echo);
  assert.deepEqual({ ...result, stdout: result.stdout.trim(), stderr: result.stderr.trim() }, { status: 3, stdout: 'saída', stderr: 'erro' });
});

// Com `--timeout 1000` na linha de comando, este teste só passa se o limite próprio prevalecer.
subprocessTest('o limite próprio vale acima do --timeout da linha de comando', () => {
  const result = runSync(process.execPath, ['-e', 'setTimeout(() => {}, 1500)']);
  assert.equal(result.status, 0, result.stderr);
});
