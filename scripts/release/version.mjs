// Versão única do produto (#744). A fonte é `[workspace.package] version` do Cargo.toml: os crates a
// herdam e o `tauri.conf.json` omite `version` para que o Tauri leia a do crate do shell. Os
// `package.json` são espelhos conferidos por `check` (no `bun run lint`, logo no `verify:local`) e
// reescritos, junto com a fonte, por `bump` (`bun run release:bump <versão>`).
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

/** `package.json` que repetem a versão do produto. */
export const MIRRORS = [
  'package.json',
  'apps/desktop/package.json',
  'apps/web/package.json',
  'packages/contracts/package.json',
];

const TAURI_CONF = 'apps/desktop/src-tauri/tauri.conf.json';
const SEMVER = /^(?:0|[1-9]\d*)\.(?:0|[1-9]\d*)\.(?:0|[1-9]\d*)(?:-[0-9A-Za-z.-]+)?$/;
const WORKSPACE_VERSION = /(\[workspace\.package\][^[]*?\nversion = ")([^"]+)(")/;
const LOCK_PACKAGE_START = /(?=^\[\[package\]\]$)/m;
const LOCK_VERSION = /^(version = ")([^"]+)(")$/m;
const BUN_WORKSPACE_VERSION = /("name": "[^"]+",\n\s*"version": ")([^"]+)(")/g;

function read(root, path) {
  return readFileSync(join(root, path), 'utf8');
}

/** Versão de `[workspace.package]` no Cargo.toml da raiz. */
export function readWorkspaceVersion(root) {
  const match = read(root, 'Cargo.toml').match(WORKSPACE_VERSION);
  if (!match) throw new Error('Cargo.toml sem `version` em [workspace.package].');
  return match[2];
}

/**
 * Espelhos cuja versão difere da fonte. O `tauri.conf.json` não pode declarar `version`: com ela,
 * o instalador deixaria de herdar a do Cargo.toml.
 */
export function checkVersions(root) {
  const expected = readWorkspaceVersion(root);
  const divergent = MIRRORS.map(file => ({ file, expected, actual: JSON.parse(read(root, file)).version }))
    .filter(({ actual }) => actual !== expected);
  const tauriVersion = JSON.parse(read(root, TAURI_CONF)).version;
  if (tauriVersion !== undefined) divergent.push({ file: TAURI_CONF, expected, actual: tauriVersion });
  return divergent;
}

/** Grava `version` na fonte, nos workspaces do Cargo.lock e do bun.lock e em todos os espelhos. */
export function bumpVersion(root, version) {
  if (!SEMVER.test(version)) {
    throw new Error(`Versão "${version}" fora do SemVer simples (MAJOR.MINOR.PATCH[-pré]).`);
  }
  writeFileSync(
    join(root, 'Cargo.toml'),
    read(root, 'Cargo.toml').replace(WORKSPACE_VERSION, `$1${version}$3`),
  );
  // Bloco do Cargo.lock sem `source` é pacote do próprio workspace; os demais vêm de registro.
  const lock = read(root, 'Cargo.lock')
    .split(LOCK_PACKAGE_START)
    .map(block =>
      block.startsWith('[[package]]') && !/^source = /m.test(block)
        ? block.replace(LOCK_VERSION, `$1${version}$3`)
        : block,
    )
    .join('');
  writeFileSync(join(root, 'Cargo.lock'), lock);
  // O bun.lock repete a versão de cada workspace, logo depois do nome, antes de "packages".
  const bunLock = read(root, 'bun.lock');
  const packagesAt = bunLock.indexOf('\n  "packages": {');
  const workspaces = packagesAt < 0 ? bunLock : bunLock.slice(0, packagesAt);
  writeFileSync(
    join(root, 'bun.lock'),
    workspaces.replace(BUN_WORKSPACE_VERSION, `$1${version}$3`) + bunLock.slice(workspaces.length),
  );
  for (const file of MIRRORS) {
    const manifest = JSON.parse(read(root, file));
    manifest.version = version;
    writeFileSync(join(root, file), `${JSON.stringify(manifest, null, 2)}\n`);
  }
}

function main([command, version]) {
  const root = process.cwd();
  if (command === 'check') {
    const divergent = checkVersions(root);
    if (divergent.length === 0) {
      console.log(`Versão do produto: ${readWorkspaceVersion(root)} (fonte e espelhos concordam).`);
      return 0;
    }
    for (const { file, expected, actual } of divergent) {
      console.error(
        file === TAURI_CONF
          ? `${file}: remova "version" (${actual}); o Tauri herda ${expected} do Cargo.toml.`
          : `${file}: versão ${actual}, mas o Cargo.toml do workspace declara ${expected}.`,
      );
    }
    console.error('Alinhe com `bun run release:bump <versão>`.');
    return 1;
  }
  if (command === 'bump' && version) {
    try {
      bumpVersion(root, version);
    } catch (error) {
      console.error(error.message);
      return 1;
    }
    console.log(`Versão do produto atualizada para ${version} no Cargo.toml, nos lockfiles e nos package.json.`);
    return 0;
  }
  console.error('Uso: version.mjs check | version.mjs bump <MAJOR.MINOR.PATCH>');
  return 1;
}

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) {
  process.exit(main(process.argv.slice(2)));
}
