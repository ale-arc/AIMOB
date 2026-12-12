// Escolhe as trilhas do gate local pelos arquivos que mudaram contra origin/main. A regra é
// conservadora: um caminho que nenhuma regra reconhece roda as duas trilhas, e qualquer dúvida
// sobre o diff (sem Git, sem origin/main, diff vazio) devolve o gate completo.
import { spawnSync } from 'node:child_process';

export const JS = 'js';
export const RUST = 'rust';
const BOTH = [JS, RUST];

// A primeira regra que casa decide. Antes de mudar uma regra, confira quem lê o caminho: testes do
// Rust leem `assurance/`, `normative/`, `protocols/` e `test/`; o web lê
// `protocols/` e `test/`; `packages/contracts` recalcula os hashes de `assurance/`; a campanha de referência (trilha Rust) lê `packages/contracts` e
// `normative/`, e o lint de JS cobre `scripts/runtime`.
const rules = [
  // Nenhum teste lê Markdown; a integridade das skills tem verificador próprio, fora do gate.
  { lanes: [], test: path => path.endsWith('.md') },
  { lanes: [], test: path => /^(docs|\.claude|\.agents|\.superpowers|\.github)\//.test(path) || ['AIMOB.code-workspace', 'skills-lock.json'].includes(path) },
  // Os dois runtimes recalculam os hashes da árvore de assurance.
  { lanes: BOTH, test: path => path.startsWith('assurance/') },
  // O auxiliar de subprocesso serve aos testes de scripts/agents, scripts/release e scripts/e2e
  // (trilha JS) e à campanha de referência (trilha Rust).
  { lanes: BOTH, test: path => path.startsWith('scripts/testing/') },
  {
    lanes: [RUST],
    test: path =>
      /^(crates|apps\/desktop\/src-tauri|normative)\//.test(path) ||
      ['Cargo.toml', 'Cargo.lock', 'rust-toolchain.toml', 'rustfmt.toml', 'clippy.toml', 'deny.toml', 'audit.toml'].includes(path),
  },
  {
    lanes: [JS],
    test: path =>
      /^(apps\/web|scripts\/(agents|release|e2e))\//.test(path) ||
      ['apps/desktop/package.json', 'bunfig.toml', 'tsconfig.base.json', 'bun.lock'].includes(path),
  },
];

export function lanesFor(path) {
  return (rules.find(rule => rule.test(path)) ?? { lanes: BOTH }).lanes;
}

// Para cada trilha escolhida, o primeiro arquivo que a puxou, para o gate dizer por que roda.
export function scopeOf(paths) {
  const reasons = new Map();
  for (const path of paths) {
    for (const lane of lanesFor(path)) if (!reasons.has(lane)) reasons.set(lane, path);
  }
  return reasons;
}

// Primeiro arquivo que pede o smoke e2e no gate local, ou `undefined`. Fica fora de `scopeOf` de
// propósito: a CI usa aquele escopo e não roda e2e.
export function smokeTrigger(paths) {
  return paths.find(path => /^apps\/(desktop|web)\//.test(path) && !path.endsWith('.md'));
}

// Escopo da CI: o do gate local, salvo que mudar um workflow roda as duas trilhas, já que é a única
// forma de ver o workflow novo funcionando. `null` (sem diff) também roda as duas.
export function ciScopeOf(paths) {
  if (!paths) return new Map(BOTH.map(lane => [lane, null]));
  const workflow = paths.find(path => path.startsWith('.github/workflows/'));
  return workflow ? new Map(BOTH.map(lane => [lane, workflow])) : scopeOf(paths);
}

// Arquivos mudados desde o ponto em que a branch saiu de origin/main, incluindo o que não foi
// commitado e os arquivos novos ainda fora do índice. `null` quando não dá para saber.
export function changedFiles(root) {
  // Dentro do pre-push o Git exporta GIT_DIR e afins do repositório que disparou o hook. Sem eles,
  // o git encontra o repositório pela pasta do gate, como o hooks.mjs.
  const env = Object.fromEntries(Object.entries(process.env).filter(([name]) => !name.startsWith('GIT_')));
  const git = args => {
    // Sem quotePath, um caminho acentuado viria escapado e entre aspas, e nenhuma regra casaria.
    const result = spawnSync('git', ['-c', 'core.quotePath=false', ...args], { cwd: root, encoding: 'utf8', env });
    return result.status === 0 ? result.stdout : null;
  };
  const base = git(['merge-base', 'HEAD', 'origin/main'])?.trim();
  if (!base) return null;
  const tracked = git(['diff', '--name-only', '--no-renames', base]);
  const untracked = git(['ls-files', '--others', '--exclude-standard']);
  if (tracked === null || untracked === null) return null;
  const paths = [...new Set(`${tracked}\n${untracked}`.split('\n').map(line => line.trim()).filter(Boolean))];
  return paths.length ? paths : null;
}
