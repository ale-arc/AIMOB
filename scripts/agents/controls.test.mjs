import { afterAll, setDefaultTimeout, test } from 'bun:test';
import assert from 'node:assert/strict';
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve, sep } from 'node:path';
import { spawn, spawnSync } from 'node:child_process';

// Cada caso sobe bun e git; sob carga (pre-push com outras worktrees compilando) os 5 s padrão
// estouram. Vale também para `bun test scripts/agents` sem o --timeout do script test.
setDefaultTimeout(30000);
// Um gate inteiro sobe uma dezena de processos bun. Com os testes do gate simultâneos num runner
// Windows de poucos núcleos, cada um levou até 66 s (CI da main em dac8652c); 30 s estouravam.
const GATE_TIMEOUT = 120000;
// Dentro de um hook o Git exporta GIT_DIR e afins; o git das fixtures não pode herdá-los,
// ou passa a agir sobre o repositório real. Os scripts testados recebem o ambiente herdado
// de propósito: assim a suíte, rodando pelo pre-push, também cobre esse cenário.
const fixtureGitEnv = Object.fromEntries(Object.entries(process.env).filter(([name]) => !name.startsWith('GIT_')));
const fixtures = [];
const sourceRoot = resolve(import.meta.dir, '../..');
const jsLane = ['contracts:build', 'js:lint', 'js:typecheck', 'js:test', 'js:bundle'];
const rustLane = ['rust:fmt', 'rust:clippy', 'rust:test', 'rust:reference'];
const gateSteps = ['version:check', ...jsLane, ...rustLane, 'rust:build', 'test:e2e'];
function fixture(failingGate = '', exitCode = 7) {
  const root = mkdtempSync(join(tmpdir(), 'aimob-agent-controls-'));
  fixtures.push(root);
  mkdirSync(join(root, 'scripts/agents'), { recursive: true });
  for (const name of ['verify-local.mjs', 'gate-scope.mjs', 'gate-stamp.mjs', 'hooks.mjs', 'skills-check.mjs']) {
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
function run(root, script, args = []) {
  return spawnSync(process.execPath, [join(root, 'scripts/agents', script), ...args], { cwd: root, encoding: 'utf8', timeout: GATE_TIMEOUT - 5000 });
}
// Versão assíncrona para os testes do gate, que rodam ao mesmo tempo (`test.concurrent`): cada um
// sobe uma dezena de processos bun e passa quase todo o tempo esperando por eles.
function runGate(root, args = []) {
  return new Promise(done => {
    const child = spawn(process.execPath, [join(root, 'scripts/agents/verify-local.mjs'), ...args], { cwd: root });
    const output = { stdout: '', stderr: '' };
    child.stdout.on('data', chunk => (output.stdout += chunk));
    child.stderr.on('data', chunk => (output.stderr += chunk));
    const timer = setTimeout(() => child.kill(), GATE_TIMEOUT - 5000);
    child.on('close', status => {
      clearTimeout(timer);
      done({ status, ...output });
    });
  });
}
// No fim do arquivo, e não depois de cada teste: com testes simultâneos, um afterEach apagaria as
// pastas de testes que ainda estão rodando.
afterAll(() => {
  for (const root of fixtures.splice(0)) {
    assert.ok(root.startsWith(resolve(tmpdir()) + sep) && root.includes('aimob-agent-controls-'));
    rmSync(root, { recursive: true, force: true });
  }
});
function trace(root) {
  return readFileSync(join(root, 'trace.txt'), 'utf8').trim().split('\n');
}
// As trilhas JS e Rust se intercalam em ordem imprevisível; cada uma, isolada, tem ordem fixa.
function only(steps, lane) {
  return steps.filter(step => lane.includes(step));
}
test.concurrent('sem Git, o gate roda o version:check e as duas trilhas completas, cada uma na sua ordem', async () => {
  const root = fixture();
  const result = await runGate(root);
  assert.equal(result.status, 0, result.stderr);
  const steps = trace(root);
  assert.equal(steps[0], 'version:check');
  assert.equal(steps[1], 'contracts:build');
  assert.deepEqual(only(steps, jsLane), jsLane);
  assert.deepEqual(only(steps, rustLane), rustLane);
  assert.equal(steps.length, 1 + jsLane.length + rustLane.length);
  assert.match(result.stdout, /Escopo: gate completo \(sem diff/);
}, GATE_TIMEOUT);
test.concurrent('falha numa trilha interrompe só ela, preserva o código de saída e mostra a saída do passo', async () => {
  const root = fixture('js:typecheck');
  const result = await runGate(root, ['--e2e']);
  assert.equal(result.status, 7, result.stderr);
  const steps = trace(root);
  assert.deepEqual(only(steps, jsLane), ['contracts:build', 'js:lint', 'js:typecheck']);
  assert.deepEqual(only(steps, rustLane), rustLane);
  assert.equal(steps.includes('test:e2e'), false);
  assert.match(result.stdout, /saída de js:typecheck/);
}, GATE_TIMEOUT);
for (const [failing, expected] of [['version:check', ['version:check']], ['contracts:build', ['version:check', 'contracts:build']]]) {
  test.concurrent(`falha em ${failing} não inicia as trilhas`, async () => {
    const root = fixture(failing);
    const result = await runGate(root);
    assert.equal(result.status, 7, result.stderr);
    assert.deepEqual(trace(root), expected);
  }, GATE_TIMEOUT);
}
// Repositório com origin/main no commit inicial e as mudanças dadas por cima, sem commit.
function scopedFixture(changes) {
  const root = fixture();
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
for (const [title, changes, args, expected] of [
  ['só documentação não roda nenhuma trilha', ['docs/adr/0099-nova.md', 'README.md'], [], ['version:check']],
  ['só apps/web roda só a trilha JS', ['apps/web/src/novo.ts'], [], ['version:check', ...jsLane]],
  ['só um crate roda só a trilha Rust', ['crates/aimob-engine/src/novo.rs'], [], ['version:check', ...rustLane]],
  ['um pacote compartilhado roda as duas trilhas', ['packages/contracts/src/novo.ts'], [], null],
  ['--full ignora o diff e roda as duas trilhas', ['docs/x.md'], ['--full'], null],
]) {
  test.concurrent(`escopo do gate: ${title}`, async () => {
    const root = scopedFixture(changes);
    const result = await runGate(root, args);
    assert.equal(result.status, 0, result.stderr);
    if (expected) assert.deepEqual(trace(root), expected);
    else assert.deepEqual(trace(root).sort(), ['version:check', ...jsLane, ...rustLane].sort());
  }, GATE_TIMEOUT);
}
// Repositório em que o rastro dos passos não muda a árvore, como o build e os testes reais, que só
// escrevem em pastas ignoradas. Sem isso o gate nunca registraria a aprovação. A mudança é só de
// documentação, para cada gate rodar só o version:check: a lógica do registro é a mesma com as
// trilhas, e os testes simultâneos não disputam CPU com gates inteiros.
const change = 'docs/mudanca.md';
function stampedFixture(failingGate = '') {
  const root = fixture(failingGate);
  writeFileSync(join(root, '.gitignore'), 'trace.txt\n');
  git(root, ['init', '-q']);
  git(root, ['add', '-A']);
  git(root, ['-c', 'user.name=t', '-c', 'user.email=t@t', 'commit', '-q', '-m', 'base']);
  git(root, ['update-ref', 'refs/remotes/origin/main', 'HEAD']);
  mkdirSync(join(root, 'docs'));
  writeFileSync(join(root, change), 'não commitada\n');
  return root;
}
test.concurrent('a mesma árvore aprovada não roda o gate de novo; mudar um arquivo ou --fresh roda', async () => {
  const root = stampedFixture();
  assert.equal((await runGate(root)).status, 0);
  assert.deepEqual(trace(root), ['version:check']);

  const repeated = await runGate(root);
  assert.equal(repeated.status, 0, repeated.stderr);
  assert.match(repeated.stdout, /já aprovado para esta árvore/);
  assert.equal(trace(root).length, 1);

  assert.equal((await runGate(root, ['--fresh'])).status, 0);
  assert.equal(trace(root).length, 2);

  writeFileSync(join(root, change), 'outra versão\n');
  assert.equal((await runGate(root)).status, 0);
  assert.equal(trace(root).length, 3);
}, 4 * GATE_TIMEOUT);
test.concurrent('um passo extra ainda não aprovado roda o gate de novo, e uma reprovação não fica registrada', async () => {
  const root = stampedFixture('rust:build');
  assert.equal((await runGate(root)).status, 0);
  assert.equal((await runGate(root, ['--release'])).status, 7);
  assert.deepEqual(trace(root), ['version:check', 'version:check', 'rust:build']);
  assert.equal((await runGate(root, ['--release'])).status, 7);
  assert.deepEqual(trace(root).slice(3), ['version:check', 'rust:build']);
}, 3 * GATE_TIMEOUT);
test.concurrent('gate inclui o build de release e o teste de fumaça só quando pedidos, depois das trilhas', async () => {
  const root = fixture();
  const result = await runGate(root, ['--e2e', '--release']);
  assert.equal(result.status, 0, result.stderr);
  assert.deepEqual(trace(root).slice(-2), ['rust:build', 'test:e2e']);
}, GATE_TIMEOUT);
test.concurrent('gate recusa opção desconhecida sem executar nada', async () => {
  const root = fixture();
  const result = await runGate(root, ['--e2', 'x']);
  assert.equal(result.status, 1);
  assert.match(result.stderr, /Opção desconhecida: --e2 x/);
  assert.equal(existsSync(join(root, 'trace.txt')), false);
}, GATE_TIMEOUT);
function git(root, args) {
  const result = spawnSync('git', args, { cwd: root, encoding: 'utf8', env: fixtureGitEnv });
  assert.equal(result.status, 0, result.stderr);
  return result.stdout.trim();
}
test('hook atua no próprio repositório mesmo com GIT_DIR de outro, como dentro de um hook', () => {
  const root = fixture();
  git(root, ['init', '-q']);
  const outer = fixture();
  git(outer, ['init', '-q']);
  const outerHook = join(outer, '.git/hooks/pre-push');
  writeFileSync(outerHook, '#!/bin/sh\necho externo\n');
  // Dentro de um pre-push o Git exporta GIT_DIR do repositório que está fazendo o push.
  const env = { ...process.env, GIT_DIR: join(outer, '.git') };
  const spawn = action => spawnSync(process.execPath, [join(root, 'scripts/agents/hooks.mjs'), action], { cwd: root, encoding: 'utf8', timeout: 30000, env });
  assert.equal(spawn('install').status, 0);
  assert.equal(existsSync(join(root, '.git/hooks/pre-push')), true);
  assert.equal(spawn('remove').status, 0);
  assert.equal(existsSync(join(root, '.git/hooks/pre-push')), false);
  assert.equal(readFileSync(outerHook, 'utf8'), '#!/bin/sh\necho externo\n');
});
test('hook opcional executa o gate e remove somente o arquivo instalado, conservando a configuração existente', () => {
  const root = fixture();
  git(root, ['init', '-q']);
  git(root, ['config', 'core.hooksPath', 'custom hooks']);
  const hooks = join(root, 'custom hooks');
  mkdirSync(hooks);
  writeFileSync(join(hooks, 'pre-commit'), '# outro hook\n');
  const installed = run(root, 'hooks.mjs', ['install']);
  assert.equal(installed.status, 0, installed.stderr);
  git(root, ['hook', 'run', 'pre-push']);
  assert.deepEqual(trace(root).sort(), ['version:check', ...jsLane, ...rustLane].sort());
  const removed = run(root, 'hooks.mjs', ['remove']);
  assert.equal(removed.status, 0, removed.stderr);
  assert.equal(existsSync(join(hooks, 'pre-push')), false);
  assert.equal(readFileSync(join(hooks, 'pre-commit'), 'utf8'), '# outro hook\n');
  assert.equal(git(root, ['config', 'core.hooksPath']), 'custom hooks');
}, GATE_TIMEOUT);
test('instalação e remoção recusam sobrescrever um pre-push de outra origem', () => {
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
  const config = spawnSync('git', ['config', '--local', '--get', 'core.hooksPath'], { cwd: root, encoding: 'utf8', env: fixtureGitEnv });
  assert.equal(config.status, 1);
});
test('remoção preserva mudanças feitas no hook após instalação', () => {
  const root = fixture();
  git(root, ['init', '-q']);
  assert.equal(run(root, 'hooks.mjs', ['install']).status, 0);
  const path = join(root, '.git/hooks/pre-push');
  const modified = readFileSync(path, 'utf8') + '# personalização\n';
  writeFileSync(path, modified);
  assert.equal(run(root, 'hooks.mjs', ['remove']).status, 1);
  assert.equal(readFileSync(path, 'utf8'), modified);
});
test('instalação branda instala o hook e preserva um hook alheio sem falhar', () => {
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
test('instalação branda fora de um repositório Git não falha', () => {
  const root = fixture();
  const result = run(root, 'hooks.mjs', ['install', '--soft']);
  assert.equal(result.status, 0, result.stderr);
});
function write(root, path, contents) {
  mkdirSync(dirname(join(root, path)), { recursive: true });
  writeFileSync(join(root, path), contents);
}
const skillEntry = { source: 'mattpocock/skills', sourceType: 'github', skillPath: 'skills/valid/SKILL.md', computedHash: '0'.repeat(64) };
test('verificador aceita skills registradas e conserva skills locais sem registro', () => {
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
test('verificador falha por skill registrada ausente sem modificar o registro', () => {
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
test('verificador falha por skill versionada para o Claude fora do registro', () => {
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
test('checkout sem skills recebe erro de preparação sem instalar arquivos', () => {
  const root = fixture();
  write(root, 'skills-lock.json', JSON.stringify({ version: 1, skills: { valid: skillEntry } }));
  const result = run(root, 'skills-check.mjs');
  assert.equal(result.status, 1);
  assert.match(result.stderr, /Instalação local.*ausente/);
  assert.equal(existsSync(join(root, '.agents')), false);
});
test('registro ilegível, JSON inválido e entradas inválidas falham explicitamente', () => {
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
test('hook permite instalar e remover repetidamente sem alterar a configuração Git', () => {
  const root = fixture();
  git(root, ['init', '-q']);
  for (const action of ['remove', 'install', 'install', 'remove', 'remove']) {
    const result = run(root, 'hooks.mjs', [action]);
    assert.equal(result.status, 0, result.stderr);
  }
  assert.equal(existsSync(join(root, '.git/hooks/pre-push')), false);
});