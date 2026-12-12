import { spawn, spawnSync } from 'node:child_process';
import { constants, setPriority } from 'node:os';
import { fileURLToPath } from 'node:url';
import { changedFiles, JS, RUST, scopeOf, smokeTrigger } from './gate-scope.mjs';
import { waitForSlot } from './gate-slot.mjs';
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
// Rodam depois das trilhas. O build de release só pega erros do próprio perfil e só entra com
// `--release`. O smoke e2e entra quando o diff toca o aplicativo; `--e2e` põe no lugar dele o
// roteiro completo, que contém o smoke, e `--no-e2e` pula os dois.
const RELEASE = 'rust:build';
const SMOKE = 'test:e2e:smoke';
const JOURNEY = 'test:e2e';
// `--full` ignora o diff e roda o gate completo. `--fresh` roda mesmo que a árvore já tenha sido
// aprovada (ver gate-stamp.mjs).
const flags = ['--full', '--fresh', '--release', '--e2e', '--no-e2e'];

const args = process.argv.slice(2);
const unknown = args.filter(arg => !flags.includes(arg));
if (unknown.length) {
  console.error(`Opção desconhecida: ${unknown.join(' ')}. Use ${flags.join(', ')}.`);
  process.exit(1);
}
if (args.includes('--e2e') && args.includes('--no-e2e')) {
  console.error('--e2e e --no-e2e se contradizem; use só um deles.');
  process.exit(1);
}

const inSeconds = ms => `${(ms / 1000).toFixed(2)}s`;
const seconds = since => inSeconds(Date.now() - since);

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

// O passo e2e a rodar, se houver, os passos que a aprovação dele cobre e o texto da saída. Sem
// diff (`changed` nulo), o gate é completo e inclui o smoke.
function chooseE2e(changed) {
  if (args.includes('--no-e2e')) return { text: 'pulado (--no-e2e)' };
  if (args.includes('--e2e')) return { step: JOURNEY, covers: [JOURNEY, SMOKE], text: 'roda o roteiro completo (--e2e)' };
  const trigger = changed && smokeTrigger(changed);
  if (changed && !trigger) return { text: 'dispensado' };
  if (process.platform !== 'win32') return { text: 'dispensado (só roda no Windows)' };
  return { step: SMOKE, covers: [SMOKE], text: trigger ? `roda o smoke (por ${trigger})` : 'roda o smoke' };
}

const started = Date.now();
const cargo = spawnSync('cargo', ['--version'], { cwd: root, encoding: 'utf8' });
console.log(`Ferramentas: Bun ${process.versions.bun ?? 'indisponível'}; ${cargo.stdout?.trim() || 'Cargo indisponível'}`);

// Lê a árvore e decide o que rodar: as trilhas que o diff contra origin/main pede, ou as duas quando
// não dá para saber.
function plan() {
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
  const e2e = chooseE2e(changed);
  console.log(`  E2E: ${e2e.text}`);

  const extraSteps = [...(args.includes('--release') ? [RELEASE] : []), ...(e2e.step ? [e2e.step] : [])];
  const plannedSteps = [...always, ...selected.flatMap(lane => [...lane.prepare, ...lane.steps]), ...extraSteps];
  return { tree: workingTree(root), selected, e2e, extraSteps, plannedSteps };
}

// A mesma árvore com os mesmos passos já aprovados: o caso do pre-push logo depois de um gate manual.
function exitIfApproved({ tree, plannedSteps }) {
  const approved = args.includes('--fresh') ? new Set() : approvedSteps(root, tree);
  if (!plannedSteps.every(step => approved.has(step))) return;
  console.log(`\nGate local já aprovado para esta árvore (${tree.slice(0, 12)}); nada a rodar. Use --fresh para rodar de novo.`);
  process.exit(0);
}

// O que vem antes dos passos pesados e não ocupa vaga.
async function prepare() {
  const planned = plan();
  exitIfApproved(planned);
  const failure = await sequence(always);
  if (failure) fail(failure);
  return planned;
}

let planned = await prepare();
// Só disputa vaga o gate que tem passo pesado a rodar; a vaga é dele até o processo terminar.
const waited = planned.selected.length || planned.extraSteps.length ? await waitForSlot(root) : 0;
// A espera pode durar minutos. Nesse tempo a árvore pode ter mudado, ou sido aprovada pelo gate que
// ocupava a vaga, então tudo o que se concluiu dela é refeito.
if (waited) planned = await prepare();
const { tree, selected, e2e, extraSteps, plannedSteps } = planned;

const prepareFailure = await sequence(selected.flatMap(lane => lane.prepare));
if (prepareFailure) fail(prepareFailure);

if (selected.length) console.log(`\nTrilhas em paralelo: ${selected.map(lane => `${lane.name} (${lane.steps.join(', ')})`).join('; ')}`);
const failures = (await Promise.all(selected.map(lane => sequence(lane.steps, { capture: true, label: `[${lane.name}] ` })))).filter(Boolean);
if (failures.length) fail(failures[0]);

const extraFailure = await sequence(extraSteps);
if (extraFailure) fail(extraFailure);

// Só registra se a árvore não mudou durante o gate: uma edição no meio não foi toda verificada.
// O roteiro completo cobre o smoke, e o pre-push da mesma árvore não o repete.
if (tree && workingTree(root) === tree) recordApproval(root, tree, [...plannedSteps, ...(e2e.covers ?? [])]);
console.log(`\nGate local aprovado em ${seconds(started)}${waited ? `, ${inSeconds(waited)} deles esperando vaga` : ''}.`);
