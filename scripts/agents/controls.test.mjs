import { afterAll, spyOn, test } from 'bun:test';
import assert from 'node:assert/strict';
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { basename, dirname, join, resolve, sep } from 'node:path';
import { DEFAULT_LIMIT, gateLimit } from './gate-slot.mjs';
import { runAsync, runSync, SUBPROCESS_TEST_TIMEOUT, subprocessTest } from '../testing/subprocess.mjs';

// Cada caso sobe bun e git, e alguns um ou mais gates inteiros: todos usam o limite de subprocessTest.
// Dentro de um hook o Git exporta GIT_DIR e afins; o git das fixtures não pode herdá-los,
// ou passa a agir sobre o repositório real. Os scripts testados recebem o ambiente herdado
// de propósito: assim a suíte, rodando pelo pre-push, também cobre esse cenário.
const fixtureGitEnv = Object.fromEntries(Object.entries(process.env).filter(([name]) => !name.startsWith('GIT_')));
const fixtures = [];
const sourceRoot = resolve(import.meta.dir, '../..');
const jsLane = ['contracts:build', 'js:lint', 'js:typecheck', 'js:test', 'js:bundle'];
const rustLane = ['rust:fmt', 'rust:clippy', 'rust:test', 'rust:reference'];
const always = ['version:check', 'numbering:check'];
const smoke = 'test:e2e:smoke';
const complete = [...always, ...jsLane, ...rustLane, smoke];
const gateSteps = [...complete, 'rust:build', 'test:e2e'];
function fixture(failingGate = '', exitCode = 7) {
  const root = mkdtempSync(join(tmpdir(), 'aimob-agent-controls-'));
  fixtures.push(root);
  mkdirSync(join(root, 'scripts/agents'), { recursive: true });
  for (const name of ['verify-local.mjs', 'gate-scope.mjs', 'gate-slot.mjs', 'gate-stamp.mjs', 'hooks.mjs', 'skills-check.mjs']) {
    const source = join(sourceRoot, 'scripts/agents', name);
    if (existsSync(source)) copyFileSync(source, join(root, 'scripts/agents', name));
  }
  writeFileSync(join(root, 'record.mjs'), `import { appendFileSync } from 'node:fs';
appendFileSync('trace.txt', process.argv[2] + '\\n');
if (process.argv[2] === ${JSON.stringify(failingGate)}) {
  console.log('saída de ' + process.argv[2]);
  process.exit(${exitCode});
}
`);
  const scripts = Object.fromEntries(gateSteps.map(name => [name, `bun record.mjs ${name}`]));
  scripts['verify:local'] = 'bun scripts/agents/verify-local.mjs';
  writeFileSync(join(root, 'package.json'), JSON.stringify({ scripts }));
  return root;
}
// Pasta de vagas própria de cada fixture, fora dela para não mudar a árvore. Na pasta real, os gates
// das fixtures esperariam o gate que está rodando esta suíte.
function slotsOf(root) {
  return `${root}-vagas`;
}
function run(root, script, args = []) {
  return runSync(process.execPath, [join(root, 'scripts/agents', script), ...args], { cwd: root });
}
// Versão assíncrona para os testes do gate, que rodam ao mesmo tempo (`test.concurrent`): cada um
// sobe uma dezena de processos bun e passa quase todo o tempo esperando por eles.
function runGate(root, args = [], { slots = slotsOf(root), limit = '1', ...options } = {}) {
  const env = { ...process.env, AIMOB_GATE_SLOTS_DIR: slots, AIMOB_GATE_LIMIT: limit };
  return runAsync(process.execPath, [join(root, 'scripts/agents/verify-local.mjs'), ...args], { cwd: root, env, ...options });
}
// No fim do arquivo, e não depois de cada teste: com testes simultâneos, um afterEach apagaria as
// pastas de testes que ainda estão rodando.
afterAll(() => {
  for (const root of fixtures.splice(0)) {
    assert.ok(root.startsWith(resolve(tmpdir()) + sep) && root.includes('aimob-agent-controls-'));
    for (const path of [root, slotsOf(root)]) rmSync(path, { recursive: true, force: true, maxRetries: 20, retryDelay: 100 });
  }
}, SUBPROCESS_TEST_TIMEOUT);
function trace(root) {
  return readFileSync(join(root, 'trace.txt'), 'utf8').trim().split('\n');
}
// As trilhas JS e Rust se intercalam em ordem imprevisível; cada uma, isolada, tem ordem fixa.
function only(steps, lane) {
  return steps.filter(step => lane.includes(step));
}
subprocessTest.concurrent('sem Git, o gate roda as conferências fixas, as duas trilhas completas, cada uma na sua ordem, e o smoke', async () => {
  const root = fixture();
  const result = await runGate(root);
  assert.equal(result.status, 0, result.stderr);
  const steps = trace(root);
  assert.deepEqual(steps.slice(0, 3), [...always, 'contracts:build']);
  assert.deepEqual(only(steps, jsLane), jsLane);
  assert.deepEqual(only(steps, rustLane), rustLane);
  assert.equal(steps.at(-1), smoke);
  assert.equal(steps.length, complete.length);
  assert.match(result.stdout, /Escopo: gate completo \(sem diff/);
});
subprocessTest.concurrent('falha numa trilha interrompe só ela, preserva o código de saída e mostra a saída do passo', async () => {
  const root = fixture('js:typecheck');
  const result = await runGate(root, ['--e2e']);
  assert.equal(result.status, 7, result.stderr);
  const steps = trace(root);
  assert.deepEqual(only(steps, jsLane), ['contracts:build', 'js:lint', 'js:typecheck']);
  assert.deepEqual(only(steps, rustLane), rustLane);
  assert.equal(steps.includes('test:e2e'), false);
  assert.match(result.stdout, /saída de js:typecheck/);
});
for (const [failing, expected] of [['version:check', ['version:check']], ['numbering:check', always], ['contracts:build', [...always, 'contracts:build']]]) {
  subprocessTest.concurrent(`falha em ${failing} não inicia as trilhas`, async () => {
    const root = fixture(failing);
    const result = await runGate(root);
    assert.equal(result.status, 7, result.stderr);
    assert.deepEqual(trace(root), expected);
  });
}
// Repositório com origin/main no commit inicial e as mudanças dadas por cima, sem commit. O rastro dos
// passos não muda a árvore, como o build e os testes reais, que só escrevem em pastas ignoradas. Sem
// isso o gate nunca registraria a aprovação, e o rastro entraria no escopo refeito após uma espera.
function scopedFixture(changes, failingGate = '') {
  const root = fixture(failingGate);
  writeFileSync(join(root, '.gitignore'), 'trace.txt\n');
  git(root, ['init', '-q']);
  git(root, ['add', '-A']);
  git(root, ['-c', 'user.name=t', '-c', 'user.email=t@t', 'commit', '-q', '-m', 'base']);
  git(root, ['update-ref', 'refs/remotes/origin/main', 'HEAD']);
  for (const path of changes) {
    mkdirSync(dirname(join(root, path)), { recursive: true });
    writeFileSync(join(root, path), 'mudança\n');
  }
  return root;
}
// Um teste por cenário, todos ao mesmo tempo: cada um sobe git e um gate inteiro.
for (const [title, changes, args, expected, e2eLine] of [
  ['só documentação não roda nenhuma trilha', ['docs/adr/0099-nova.md', 'README.md'], [], always, /^dispensado$/],
  ['só apps/web roda a trilha JS e o smoke', ['apps/web/src/novo.ts'], [], [...always, ...jsLane, smoke], /^roda o smoke \(por apps\/web\/src\/novo\.ts\)$/],
  ['só o shell roda a trilha Rust e o smoke', ['apps/desktop/src-tauri/src/novo.rs'], [], [...always, ...rustLane, smoke], /^roda o smoke \(por apps\/desktop\/src-tauri\/src\/novo\.rs\)$/],
  ['--no-e2e pula o smoke que o diff pediria', ['apps/web/src/novo.ts'], ['--no-e2e'], [...always, ...jsLane], /^pulado \(--no-e2e\)$/],
  ['--e2e força o roteiro completo mesmo sem o diff pedir', ['docs/x.md'], ['--e2e'], [...always, 'test:e2e'], /^roda o roteiro completo \(--e2e\)$/],
  ['--e2e troca o smoke pelo roteiro completo, que o contém', ['apps/web/src/novo.ts'], ['--e2e'], [...always, ...jsLane, 'test:e2e'], /^roda o roteiro completo \(--e2e\)$/],
  ['só um crate roda só a trilha Rust', ['crates/aimob-engine/src/novo.rs'], [], [...always, ...rustLane], /^dispensado$/],
  ['um pacote compartilhado roda as duas trilhas, sem o smoke', ['packages/contracts/src/novo.ts'], [], [...always, ...jsLane, ...rustLane], /^dispensado$/],
  ['--full ignora o diff e roda as duas trilhas e o smoke', ['docs/x.md'], ['--full'], complete, /^roda o smoke$/],
]) {
  subprocessTest.concurrent(`escopo do gate: ${title}`, async () => {
    const root = scopedFixture(changes);
    const result = await runGate(root, args);
    assert.equal(result.status, 0, result.stderr);
    const steps = trace(root);
    // As duas trilhas se intercalam; com uma só, a ordem é fixa.
    if (expected.includes(jsLane[0]) && expected.includes(rustLane[0])) assert.deepEqual(steps.sort(), [...expected].sort());
    else assert.deepEqual(steps, expected);
    assert.match(/^ {2}E2E: (.*)$/m.exec(result.stdout)?.[1], e2eLine);
  });
}
// A mudança é só de documentação, para cada gate rodar só as conferências fixas: a lógica do registro
// é a mesma com as trilhas, e os testes simultâneos não disputam CPU com gates inteiros.
const change = 'docs/mudanca.md';
function stampedFixture(failingGate = '') {
  return scopedFixture([change], failingGate);
}
subprocessTest.concurrent('a mesma árvore aprovada não roda o gate de novo; mudar um arquivo ou --fresh roda', async () => {
  const root = stampedFixture();
  assert.equal((await runGate(root)).status, 0);
  assert.deepEqual(trace(root), always);

  const repeated = await runGate(root);
  assert.equal(repeated.status, 0, repeated.stderr);
  assert.match(repeated.stdout, /já aprovado para esta árvore/);
  assert.equal(trace(root).length, always.length);

  assert.equal((await runGate(root, ['--fresh'])).status, 0);
  assert.equal(trace(root).length, 2 * always.length);

  writeFileSync(join(root, change), 'outra versão\n');
  assert.equal((await runGate(root)).status, 0);
  assert.equal(trace(root).length, 3 * always.length);
}, 4 * SUBPROCESS_TEST_TIMEOUT);
subprocessTest.concurrent('um passo extra ainda não aprovado roda o gate de novo, e uma reprovação não fica registrada', async () => {
  const root = stampedFixture('rust:build');
  assert.equal((await runGate(root)).status, 0);
  assert.equal((await runGate(root, ['--release'])).status, 7);
  assert.deepEqual(trace(root), [...always, ...always, 'rust:build']);
  assert.equal((await runGate(root, ['--release'])).status, 7);
  assert.deepEqual(trace(root).slice(2 * always.length + 1), [...always, 'rust:build']);
}, 3 * SUBPROCESS_TEST_TIMEOUT);
subprocessTest.concurrent('o roteiro completo aprovado dispensa o smoke da mesma árvore, e pulá-lo não o aprova', async () => {
  const root = stampedFixture();
  mkdirSync(join(root, 'apps/desktop'), { recursive: true });
  writeFileSync(join(root, 'apps/desktop/package.json'), '{}\n');
  assert.equal((await runGate(root, ['--no-e2e'])).status, 0);
  assert.equal(trace(root).includes(smoke), false);
  assert.equal((await runGate(root, ['--e2e'])).status, 0);
  assert.equal(trace(root).at(-1), 'test:e2e');
  const pushed = await runGate(root);
  assert.equal(pushed.status, 0, pushed.stderr);
  assert.match(pushed.stdout, /já aprovado para esta árvore/);
  assert.equal(trace(root).includes(smoke), false);
}, 3 * SUBPROCESS_TEST_TIMEOUT);
subprocessTest.concurrent('gate recusa --e2e com --no-e2e sem executar nada', async () => {
  const root = fixture();
  const result = await runGate(root, ['--e2e', '--no-e2e']);
  assert.equal(result.status, 1);
  assert.match(result.stderr, /se contradizem/);
  assert.equal(existsSync(join(root, 'trace.txt')), false);
});
subprocessTest.concurrent('gate inclui o build de release e o roteiro completo só quando pedidos, depois das trilhas', async () => {
  const root = fixture();
  const result = await runGate(root, ['--e2e', '--release']);
  assert.equal(result.status, 0, result.stderr);
  assert.deepEqual(trace(root).slice(-2), ['rust:build', 'test:e2e']);
});
subprocessTest.concurrent('gate recusa opção desconhecida sem executar nada', async () => {
  const root = fixture();
  const result = await runGate(root, ['--e2', 'x']);
  assert.equal(result.status, 1);
  assert.match(result.stderr, /Opção desconhecida: --e2 x/);
  assert.equal(existsSync(join(root, 'trace.txt')), false);
});
// Gate que ocupa uma vaga em `slots` e fica num passo até `release()`. Resolve já com a vaga ocupada.
async function holdingGate(slots, options = {}) {
  const root = scopedFixture(rustChange);
  const manifest = join(root, 'package.json');
  const { scripts } = JSON.parse(readFileSync(manifest, 'utf8'));
  scripts['rust:fmt'] = 'bun hold.mjs';
  writeFileSync(manifest, JSON.stringify({ scripts }));
  writeFileSync(
    join(root, 'hold.mjs'),
    `import { existsSync, writeFileSync } from 'node:fs';
writeFileSync('ocupada', '');
for (const until = Date.now() + ${SUBPROCESS_TEST_TIMEOUT}; !existsSync('solte') && Date.now() < until; ) await Bun.sleep(50);
`,
  );
  const finished = runGate(root, [], { slots, ...options });
  await Promise.race([finished, until(() => existsSync(join(root, 'ocupada')))]);
  return { root, finished, release: () => writeFileSync(join(root, 'solte'), '') };
}
// O gate já disse que espera por `holder`? Confere só o nome da pasta: no runner da CI, `TEMP` vem no
// formato curto (`RUNNER~1`) e o gate mostra o caminho longo.
function waitsFor(text, holder) {
  return text.includes('Esperando vaga') && text.includes(`${basename(holder.root)}${sep} (PID `);
}
async function until(condition) {
  while (!condition()) await Bun.sleep(50);
}
const rustChange = ['crates/aimob-engine/src/novo.rs'];
subprocessTest.concurrent('com a vaga ocupada, o segundo gate diz por quem espera e roda quando ela é liberada', async () => {
  const root = scopedFixture(rustChange);
  const slots = slotsOf(root);
  const first = await holdingGate(slots);
  let stepsWhileWaiting;
  const second = await runGate(root, [], {
    slots,
    onStdout: text => {
      if (stepsWhileWaiting || !waitsFor(text, first)) return;
      stepsWhileWaiting = trace(root);
      first.release();
    },
  });
  assert.equal(second.status, 0, second.stderr);
  assert.deepEqual(stepsWhileWaiting, always);
  // As conferências fixas se repetem depois da espera, como o resto do que se leu da árvore.
  assert.deepEqual(trace(root), [...always, ...always, ...rustLane]);
  assert.match(second.stdout, /Esperando vaga há \d+s \(limite de 1 por vez nesta máquina\)/);
  assert.match(second.stdout, /\(PID \d+\), desde \d{2}\/\d{2}\/\d{4}, \d{2}:\d{2}:\d{2}/);
  assert.match(second.stdout, /s deles esperando vaga/);
  assert.equal((await first.finished).status, 0);
});
subprocessTest.concurrent('a vaga de um gate morto é retomada, mesmo com um passo dele ainda vivo', async () => {
  const root = scopedFixture(rustChange);
  const slots = slotsOf(root);
  const death = new AbortController();
  const first = await holdingGate(slots, { signal: death.signal });
  const second = runGate(root, [], { slots, onStdout: text => waitsFor(text, first) && death.abort() });
  await assert.rejects(first.finished, { name: 'AbortError' });
  const result = await second;
  first.release();
  assert.equal(result.status, 0, result.stderr);
  assert.deepEqual(trace(root), [...always, ...always, ...rustLane]);
});
subprocessTest.concurrent('um arquivo mudado durante a espera entra no escopo do gate', async () => {
  const root = scopedFixture(rustChange);
  const slots = slotsOf(root);
  const first = await holdingGate(slots);
  const second = await runGate(root, [], {
    slots,
    onStdout: text => {
      if (!waitsFor(text, first)) return;
      write(root, 'apps/web/src/novo.ts', 'mudança\n');
      first.release();
    },
  });
  assert.equal(second.status, 0, second.stderr);
  assert.deepEqual(only(trace(root), jsLane), jsLane);
  assert.deepEqual(only(trace(root), rustLane), rustLane);
  assert.equal((await first.finished).status, 0);
});
subprocessTest.concurrent('o registro de um dono que já saiu não ocupa vaga, nem com o PID reaproveitado por outro processo', async () => {
  const root = scopedFixture(rustChange);
  mkdirSync(slotsOf(root));
  // O PID desta suíte existe, mas nenhum gate segura a trava.
  writeFileSync(join(slotsOf(root), 'vaga-1.json'), JSON.stringify({ root: 'outra', pid: process.pid, since: new Date().toISOString() }));
  const result = await runGate(root);
  assert.equal(result.status, 0, result.stderr);
  assert.doesNotMatch(result.stdout, /Esperando vaga/);
});
subprocessTest.concurrent('com a vaga ocupada, a árvore já aprovada e o gate sem trilha terminam sem esperar', async () => {
  const root = stampedFixture();
  write(root, rustChange[0], 'mudança\n');
  const slots = slotsOf(root);
  assert.equal((await runGate(root)).status, 0);
  const first = await holdingGate(slots);
  const approved = await runGate(root);
  const docsOnly = await runGate(scopedFixture(['docs/x.md']), [], { slots });
  // Os dois terminaram com o primeiro gate ainda na vaga.
  first.release();
  assert.match(approved.stdout, /já aprovado para esta árvore/);
  assert.equal(docsOnly.status, 0, docsOnly.stderr);
  for (const { stdout } of [approved, docsOnly]) assert.doesNotMatch(stdout, /Esperando vaga/);
  assert.equal((await first.finished).status, 0);
}, 2 * SUBPROCESS_TEST_TIMEOUT);
subprocessTest.concurrent('gates que começam juntos não dividem a vaga, e o que esperou pela própria árvore não a repete', async () => {
  const roots = Array.from({ length: 4 }, () => scopedFixture(rustChange));
  const shared = join(slotsOf(roots[0]), 'rastro.txt');
  mkdirSync(dirname(shared));
  for (const root of roots) {
    writeFileSync(join(root, 'record.mjs'), `import { appendFileSync } from 'node:fs';
if (process.argv[2].startsWith('rust:')) appendFileSync(${JSON.stringify(shared)}, process.argv[2] + '\\n');
`);
  }
  const results = await Promise.all([...roots, roots[0]].map(root => runGate(root, [], { slots: dirname(shared) })));
  for (const result of results) assert.equal(result.status, 0, result.stderr);
  // Com dois gates na mesma vaga, os passos de um apareceriam no meio dos do outro.
  assert.deepEqual(readFileSync(shared, 'utf8').trim().split('\n'), roots.flatMap(() => rustLane));
  assert.equal(results.filter(result => /já aprovado para esta árvore/.test(result.stdout)).length, 1);
}, 2 * SUBPROCESS_TEST_TIMEOUT);
subprocessTest.concurrent('AIMOB_GATE_LIMIT=2 deixa um segundo gate rodar ao lado do primeiro', async () => {
  const root = scopedFixture(rustChange);
  const first = await holdingGate(slotsOf(root));
  const second = await runGate(root, [], { limit: '2' });
  first.release();
  assert.equal(second.status, 0, second.stderr);
  assert.doesNotMatch(second.stdout, /Esperando vaga/);
  assert.equal((await first.finished).status, 0);
});
subprocessTest.concurrent('sem conseguir usar a pasta de vagas, o gate avisa e roda', async () => {
  const root = scopedFixture(rustChange);
  // Um arquivo no lugar da pasta.
  writeFileSync(slotsOf(root), '');
  const result = await runGate(root);
  assert.equal(result.status, 0, result.stderr);
  assert.match(result.stderr, /Sem limite de gates simultâneos nesta execução/);
  assert.deepEqual(trace(root), [...always, ...rustLane]);
});
test('AIMOB_GATE_LIMIT inválida fica no padrão, nunca em zero nem sem limite', () => {
  const warn = spyOn(console, 'warn').mockImplementation(() => {});
  try {
    for (const value of ['0', '-1', '1.5', 'dois', ' ', '2x', 'Infinity']) assert.equal(gateLimit(value), DEFAULT_LIMIT, value);
    assert.equal(warn.mock.calls.length, 7);
    assert.equal(gateLimit(''), DEFAULT_LIMIT);
    assert.equal(gateLimit('3'), 3);
    assert.equal(warn.mock.calls.length, 7);
  } finally {
    warn.mockRestore();
  }
});
function git(root, args) {
  // O `git hook run` chega ao gate, que também usa a pasta de vagas da fixture.
  const result = runSync('git', args, { cwd: root, env: { ...fixtureGitEnv, AIMOB_GATE_SLOTS_DIR: slotsOf(root) } });
  assert.equal(result.status, 0, result.stderr);
  return result.stdout.trim();
}
subprocessTest('hook atua no próprio repositório mesmo com GIT_DIR de outro, como dentro de um hook', () => {
  const root = fixture();
  git(root, ['init', '-q']);
  const outer = fixture();
  git(outer, ['init', '-q']);
  const outerHook = join(outer, '.git/hooks/pre-push');
  writeFileSync(outerHook, '#!/bin/sh\necho externo\n');
  // Dentro de um pre-push o Git exporta GIT_DIR do repositório que está fazendo o push.
  const env = { ...process.env, GIT_DIR: join(outer, '.git') };
  const spawn = action => runSync(process.execPath, [join(root, 'scripts/agents/hooks.mjs'), action], { cwd: root, env });
  assert.equal(spawn('install').status, 0);
  assert.equal(existsSync(join(root, '.git/hooks/pre-push')), true);
  assert.equal(spawn('remove').status, 0);
  assert.equal(existsSync(join(root, '.git/hooks/pre-push')), false);
  assert.equal(readFileSync(outerHook, 'utf8'), '#!/bin/sh\necho externo\n');
});
subprocessTest('hook opcional executa o gate e remove somente o arquivo instalado, conservando a configuração existente', () => {
  const root = fixture();
  git(root, ['init', '-q']);
  git(root, ['config', 'core.hooksPath', 'custom hooks']);
  const hooks = join(root, 'custom hooks');
  mkdirSync(hooks);
  writeFileSync(join(hooks, 'pre-commit'), '# outro hook\n');
  const installed = run(root, 'hooks.mjs', ['install']);
  assert.equal(installed.status, 0, installed.stderr);
  git(root, ['hook', 'run', 'pre-push']);
  assert.deepEqual(trace(root).sort(), [...complete].sort());
  const removed = run(root, 'hooks.mjs', ['remove']);
  assert.equal(removed.status, 0, removed.stderr);
  assert.equal(existsSync(join(hooks, 'pre-push')), false);
  assert.equal(readFileSync(join(hooks, 'pre-commit'), 'utf8'), '# outro hook\n');
  assert.equal(git(root, ['config', 'core.hooksPath']), 'custom hooks');
});
subprocessTest('instalação e remoção recusam sobrescrever um pre-push de outra origem', () => {
  const root = fixture();
  git(root, ['init', '-q']);
  const path = join(root, '.git/hooks/pre-push');
  writeFileSync(path, '#!/bin/sh\nexit 3\n');
  for (const action of ['install', 'remove']) {
    const result = run(root, 'hooks.mjs', [action]);
    assert.equal(result.status, 1);
    assert.match(result.stderr, /preservado/);
    assert.equal(readFileSync(path, 'utf8'), '#!/bin/sh\nexit 3\n');
  }
  const config = runSync('git', ['config', '--local', '--get', 'core.hooksPath'], { cwd: root, env: fixtureGitEnv });
  assert.equal(config.status, 1);
});
subprocessTest('remoção preserva mudanças feitas no hook após instalação', () => {
  const root = fixture();
  git(root, ['init', '-q']);
  assert.equal(run(root, 'hooks.mjs', ['install']).status, 0);
  const path = join(root, '.git/hooks/pre-push');
  const modified = readFileSync(path, 'utf8') + '# personalização\n';
  writeFileSync(path, modified);
  assert.equal(run(root, 'hooks.mjs', ['remove']).status, 1);
  assert.equal(readFileSync(path, 'utf8'), modified);
});
subprocessTest('instalação branda instala o hook e preserva um hook alheio sem falhar', () => {
  const root = fixture();
  git(root, ['init', '-q']);
  const path = join(root, '.git/hooks/pre-push');
  for (let i = 0; i < 2; i++) {
    const result = run(root, 'hooks.mjs', ['install', '--soft']);
    assert.equal(result.status, 0, result.stderr);
  }
  assert.match(readFileSync(path, 'utf8'), /verify:local/);
  const foreign = '#!/bin/sh\necho alheio\n';
  writeFileSync(path, foreign);
  const result = run(root, 'hooks.mjs', ['install', '--soft']);
  assert.equal(result.status, 0, result.stderr);
  assert.match(result.stderr, /preservado/);
  assert.equal(readFileSync(path, 'utf8'), foreign);
  assert.equal(run(root, 'hooks.mjs', ['install']).status, 1);
});
subprocessTest('instalação branda fora de um repositório Git não falha', () => {
  const root = fixture();
  const result = run(root, 'hooks.mjs', ['install', '--soft']);
  assert.equal(result.status, 0, result.stderr);
});
function write(root, path, contents) {
  mkdirSync(dirname(join(root, path)), { recursive: true });
  writeFileSync(join(root, path), contents);
}
const skillEntry = { source: 'mattpocock/skills', sourceType: 'github', skillPath: 'skills/valid/SKILL.md', computedHash: '0'.repeat(64) };
subprocessTest('verificador aceita skills registradas e conserva skills locais sem registro', () => {
  const root = fixture();
  const lock = JSON.stringify({ version: 1, skills: { valid: skillEntry } });
  write(root, 'skills-lock.json', lock);
  write(root, '.agents/skills/valid/SKILL.md', '---\nname: valid\n---\n');
  write(root, '.agents/skills/custom/SKILL.md', '# personalização');
  const result = run(root, 'skills-check.mjs');
  assert.equal(result.status, 0, result.stderr);
  assert.equal(readFileSync(join(root, 'skills-lock.json'), 'utf8'), lock);
  assert.equal(readFileSync(join(root, '.agents/skills/custom/SKILL.md'), 'utf8'), '# personalização');
});
subprocessTest('verificador falha por skill registrada ausente sem modificar o registro', () => {
  const root = fixture();
  const lock = JSON.stringify({ version: 1, skills: { valid: skillEntry, missing: skillEntry } });
  write(root, 'skills-lock.json', lock);
  write(root, '.agents/skills/valid/SKILL.md', '# valid');
  const result = run(root, 'skills-check.mjs');
  assert.equal(result.status, 1);
  assert.match(result.stderr, /missing/);
  assert.equal(readFileSync(join(root, 'skills-lock.json'), 'utf8'), lock);
  assert.equal(existsSync(join(root, '.agents/skills/missing')), false);
});
subprocessTest('verificador falha por skill versionada para o Claude fora do registro', () => {
  const root = fixture();
  const lock = JSON.stringify({ version: 1, skills: { valid: skillEntry } });
  write(root, 'skills-lock.json', lock);
  write(root, '.agents/skills/valid/SKILL.md', '# valid');
  write(root, '.claude/skills/valid/SKILL.md', '# valid');
  write(root, '.claude/skills/avulsa/SKILL.md', '# avulsa');
  const result = run(root, 'skills-check.mjs');
  assert.equal(result.status, 1);
  assert.match(result.stderr, /avulsa/);
  assert.doesNotMatch(result.stderr, /valid/);
  assert.equal(readFileSync(join(root, 'skills-lock.json'), 'utf8'), lock);
});
subprocessTest('checkout sem skills recebe erro de preparação sem instalar arquivos', () => {
  const root = fixture();
  write(root, 'skills-lock.json', JSON.stringify({ version: 1, skills: { valid: skillEntry } }));
  const result = run(root, 'skills-check.mjs');
  assert.equal(result.status, 1);
  assert.match(result.stderr, /Instalação local.*ausente/);
  assert.equal(existsSync(join(root, '.agents')), false);
});
subprocessTest('registro ilegível, JSON inválido e entradas inválidas falham explicitamente', () => {
  const root = fixture();
  assert.equal(run(root, 'skills-check.mjs').status, 1);
  write(root, '.agents/skills/valid/SKILL.md', '# valid');
  for (const contents of ['{', 'null', JSON.stringify({ version: 1, skills: [] }), JSON.stringify({ version: 1, skills: { valid: {} } }), JSON.stringify({ version: 1, skills: { '../escape': skillEntry } })]) {
    write(root, 'skills-lock.json', contents);
    const result = run(root, 'skills-check.mjs');
    assert.equal(result.status, 1, contents);
    assert.equal(readFileSync(join(root, 'skills-lock.json'), 'utf8'), contents);
  }
});
subprocessTest('hook permite instalar e remover repetidamente sem alterar a configuração Git', () => {
  const root = fixture();
  git(root, ['init', '-q']);
  for (const action of ['remove', 'install', 'install', 'remove', 'remove']) {
    const result = run(root, 'hooks.mjs', [action]);
    assert.equal(result.status, 0, result.stderr);
  }
  assert.equal(existsSync(join(root, '.git/hooks/pre-push')), false);
});