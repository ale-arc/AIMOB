import { spawn, spawnSync } from 'node:child_process';
import { constants, setPriority } from 'node:os';
import { fileURLToPath } from 'node:url';
import { changedFiles, JS, RUST, scopeOf } from './gate-scope.mjs';
import { approvedSteps, recordApproval, workingTree } from './gate-stamp.mjs';

const root = fileURLToPath(new URL('../../', import.meta.url));

// O gate ocupa todos os núcleos. Com prioridade abaixo do normal, que os processos filhos herdam, o
// resto da máquina continua respondendo e o gate só perde CPU quando outro programa a pede.
// `AIMOB_GATE_PRIORITY=normal` mantém a prioridade de quem chamou.
if (process.env.AIMOB_GATE_PRIORITY !== 'normal') {
  try {
    setPriority(constants.priority.PRIORITY_BELOW_NORMAL);
  } catch {
    // Sem permissão para mudar a prioridade, o gate roda como antes.
  }
}

// Rodam sempre e custam décimos de segundo: os espelhos de versão do Cargo e dos package.json, e os
// números repetidos de ADR e perfil normativo, que uma mudança só em `docs/` também pode trazer.
const always = ['version:check', 'numbering:check'];
// JS e Rust não dependem um do outro e rodam ao mesmo tempo. A trilha JS começa pelo build dos
// contratos, que os pacotes JS importam. Dentro de cada trilha, a ordem vai do passo mais rápido ao
// mais lento, para a falha comum aparecer cedo. O `rust:check` fica de fora porque o
// `rust:clippy --all-targets` já o cobre. Tudo o que chama `cargo` fica na trilha Rust: duas
// chamadas simultâneas disputam o lock da `target` e uma espera a outra.
const lanes = [
  { id: JS, name: 'JS', prepare: ['contracts:build'], steps: ['js:lint', 'js:typecheck', 'js:test', 'js:bundle'] },
  { id: RUST, name: 'Rust', prepare: [], steps: ['rust:fmt', 'rust:clippy', 'rust:test', 'rust:reference'] },
];
// Passos lentos que o gate padrão dispensa, na ordem em que rodam depois das trilhas. O build de
// release só pega erros do próprio perfil; o teste de fumaça já compila o app de release.
const extras = { '--release': 'rust:build', '--e2e': 'test:e2e' };
// `--full` ignora o diff e roda as duas trilhas. `--fresh` roda mesmo que a árvore já tenha sido
// aprovada (ver gate-stamp.mjs).
const flags = ['--full', '--fresh', ...Object.keys(extras)];

const args = process.argv.slice(2);
const unknown = args.filter(arg => !flags.includes(arg));
if (unknown.length) {
  console.error(`Opção desconhecida: ${unknown.join(' ')}. Use ${flags.join(', ')}.`);
  process.exit(1);
}

const seconds = since => `${((Date.now() - since) / 1000).toFixed(2)}s`;

// Roda `bun run <step>`. Com `capture`, guarda a saída para mostrá-la só se o passo falhar, já que
// duas trilhas escrevendo no terminal ao mesmo tempo embaralhariam as linhas.
function run(step, { capture = false, label = '' } = {}) {
  const started = Date.now();
  return new Promise(done => {
    const output = [];
    const child = spawn('bun', ['run', step], { cwd: root, stdio: capture ? ['ignore', 'pipe', 'pipe'] : 'inherit' });
    if (capture) {
      child.stdout.on('data', chunk => output.push(chunk));
      child.stderr.on('data', chunk => output.push(chunk));
    }
    const finish = (status, reason) => {
      const ok = status === 0;
      console.log(`${label}${step}: ${ok ? 'ok' : 'falhou'} em ${seconds(started)}`);
      if (!ok && capture) process.stdout.write(Buffer.concat(output));
      done({ step, ok, status, reason });
    };
    child.on('error', error => finish(null, error.message));
    child.on('close', (status, signal) => finish(status, signal ?? status));
  });
}

async function sequence(steps, options) {
  for (const step of steps) {
    const result = await run(step, options);
    if (!result.ok) return result;
  }
  return null;
}

function fail(result) {
  console.error(`Gate ${result.step} falhou: ${result.reason}`);
  process.exit(result.status > 0 ? result.status : 1);
}

const started = Date.now();
const cargo = spawnSync('cargo', ['--version'], { cwd: root, encoding: 'utf8' });
console.log(`Ferramentas: Bun ${process.versions.bun ?? 'indisponível'}; ${cargo.stdout?.trim() || 'Cargo indisponível'}`);

// Escopo: as trilhas que o diff contra origin/main pede, ou as duas quando não dá para saber.
const changed = args.includes('--full') ? null : changedFiles(root);
const reasons = changed ? scopeOf(changed) : new Map(lanes.map(lane => [lane.id, null]));
const selected = lanes.filter(lane => reasons.has(lane.id));
if (args.includes('--full')) console.log('\nEscopo: gate completo (--full).');
else if (!changed) console.log('\nEscopo: gate completo (sem diff contra origin/main para escolher as trilhas).');
else {
  console.log(`\nEscopo: ${changed.length} arquivo(s) mudado(s) contra origin/main.`);
  for (const lane of lanes) console.log(`  ${lane.name}: ${reasons.has(lane.id) ? `roda (por ${reasons.get(lane.id)})` : 'dispensada'}`);
  if (!selected.length) console.log('  Nenhuma trilha: as mudanças não tocam código nem dados lidos por testes. Use --full para forçar.');
}

const extraSteps = Object.entries(extras).filter(([flag]) => args.includes(flag)).map(([, step]) => step);
const plannedSteps = [...always, ...selected.flatMap(lane => [...lane.prepare, ...lane.steps]), ...extraSteps];
// A mesma árvore com os mesmos passos já aprovados: o caso do pre-push logo depois de um gate manual.
const tree = workingTree(root);
const approved = args.includes('--fresh') ? new Set() : approvedSteps(root, tree);
if (plannedSteps.every(step => approved.has(step))) {
  console.log(`\nGate local já aprovado para esta árvore (${tree.slice(0, 12)}); nada a rodar. Use --fresh para rodar de novo.`);
  process.exit(0);
}

const alwaysFailure = await sequence(always);
if (alwaysFailure) fail(alwaysFailure);

const prepareFailure = await sequence(selected.flatMap(lane => lane.prepare));
if (prepareFailure) fail(prepareFailure);

if (selected.length) console.log(`\nTrilhas em paralelo: ${selected.map(lane => `${lane.name} (${lane.steps.join(', ')})`).join('; ')}`);
const failures = (await Promise.all(selected.map(lane => sequence(lane.steps, { capture: true, label: `[${lane.name}] ` })))).filter(Boolean);
if (failures.length) fail(failures[0]);

const extraFailure = await sequence(extraSteps);
if (extraFailure) fail(extraFailure);

// Só registra se a árvore não mudou durante o gate: uma edição no meio não foi toda verificada.
if (tree && workingTree(root) === tree) recordApproval(root, tree, plannedSteps);
console.log(`\nGate local aprovado em ${seconds(started)}.`);
