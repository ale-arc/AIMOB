// Registro da última árvore que o gate aprovou, para o pre-push não repetir um gate que acabou de
// passar sobre os mesmos arquivos. A árvore é a da pasta de trabalho, com as mudanças não
// commitadas e os arquivos novos fora do .gitignore, como o gate os viu. O registro fica no
// diretório Git da worktree, fora do repositório, e cada worktree tem o seu.
import { copyFileSync, existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { spawnSync } from 'node:child_process';

// Como em gate-scope.mjs: dentro do pre-push o Git exporta GIT_DIR e afins do repositório que
// disparou o hook, e o git tem de encontrar o repositório pela pasta do gate.
function git(root, args, extraEnv = {}) {
  const env = { ...Object.fromEntries(Object.entries(process.env).filter(([name]) => !name.startsWith('GIT_'))), ...extraEnv };
  const result = spawnSync('git', args, { cwd: root, encoding: 'utf8', env });
  return result.status === 0 ? result.stdout.trim() : null;
}

// Id da árvore da pasta de trabalho, montada num índice temporário para não tocar o índice real.
// `null` fora do Git ou se algum passo falhar: sem árvore, o gate roda como sempre.
export function workingTree(root) {
  const index = git(root, ['rev-parse', '--git-path', 'index']);
  if (!index) return null;
  const scratch = mkdtempSync(join(tmpdir(), 'aimob-gate-index-'));
  try {
    const temporary = join(scratch, 'index');
    // Copiar o índice real aproveita as informações de stat dele, e o `add` só relê o que mudou.
    if (existsSync(resolve(root, index))) copyFileSync(resolve(root, index), temporary);
    const env = { GIT_INDEX_FILE: temporary };
    if (git(root, ['add', '-A'], env) === null) return null;
    return git(root, ['write-tree'], env);
  } finally {
    rmSync(scratch, { recursive: true, force: true });
  }
}

function stampPath(root) {
  const path = git(root, ['rev-parse', '--git-path', 'aimob-gate.json']);
  return path ? resolve(root, path) : null;
}

// Passos já aprovados para esta árvore; vazio se o registro é de outra árvore ou não existe.
export function approvedSteps(root, tree) {
  const path = tree && stampPath(root);
  if (!path || !existsSync(path)) return new Set();
  try {
    const stamp = JSON.parse(readFileSync(path, 'utf8'));
    return new Set(stamp.tree === tree && Array.isArray(stamp.steps) ? stamp.steps : []);
  } catch {
    return new Set();
  }
}

// Acrescenta os passos aprovados agora aos que a mesma árvore já tinha; outra árvore recomeça.
export function recordApproval(root, tree, steps) {
  const path = tree && stampPath(root);
  if (!path) return;
  const merged = [...new Set([...approvedSteps(root, tree), ...steps])].sort();
  writeFileSync(path, `${JSON.stringify({ tree, steps: merged }, null, 2)}\n`);
}
