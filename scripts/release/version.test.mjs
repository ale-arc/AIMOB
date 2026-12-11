import { afterEach, test } from 'bun:test';
import assert from 'node:assert/strict';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve, sep } from 'node:path';
import { runSync, subprocessTest } from '../testing/subprocess.mjs';
import { bumpVersion, checkVersions, MIRRORS, readWorkspaceVersion } from './version.mjs';

const script = resolve(import.meta.dir, 'version.mjs');
const fixtures = [];

const CARGO_TOML = `[workspace]
members = ["crates/a"]

[workspace.package]
version = "0.1.0"
edition = "2024"

[workspace.dependencies]
serde = { version = "=1.0.229", features = ["derive"] }
`;

const CARGO_LOCK = `version = 4

[[package]]
name = "aimob-core"
version = "0.1.0"
dependencies = [
 "serde",
]

[[package]]
name = "serde"
version = "0.1.0"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "abc"
`;

const BUN_LOCK = `{
  "lockfileVersion": 3,
  "workspaces": {
    "": {
      "name": "aimob",
    },
    "apps/web": {
      "name": "@aimob/web",
      "version": "0.1.0",
      "dependencies": {
        "vite": "8.1.5",
      },
    },
  },
  "packages": {
    "yocto": ["yocto@0.1.0", "", {
      "name": "yocto",
      "version": "0.1.0",
    }, "sha512-x"],
  }
}
`;

function write(root, path, content) {
  mkdirSync(dirname(join(root, path)), { recursive: true });
  writeFileSync(join(root, path), content);
}

function packageJson(version) {
  return `${JSON.stringify({ name: 'pacote', version, private: true }, null, 2)}\n`;
}

function fixture(versions = {}, tauriConf = { productName: 'AIMOB' }) {
  const root = mkdtempSync(join(tmpdir(), 'aimob-release-version-'));
  fixtures.push(root);
  write(root, 'Cargo.toml', CARGO_TOML);
  write(root, 'Cargo.lock', CARGO_LOCK);
  write(root, 'bun.lock', BUN_LOCK);
  for (const mirror of MIRRORS) write(root, mirror, packageJson(versions[mirror] ?? '0.1.0'));
  write(root, 'apps/desktop/src-tauri/tauri.conf.json', JSON.stringify(tauriConf));
  return root;
}

function run(root, args) {
  return runSync(process.execPath, [script, ...args], { cwd: root });
}

afterEach(() => {
  for (const root of fixtures.splice(0)) {
    assert.ok(root.startsWith(resolve(tmpdir()) + sep) && root.includes('aimob-release-version-'));
    rmSync(root, { recursive: true, force: true });
  }
});

test('a fonte é a versão de [workspace.package] do Cargo.toml', () => {
  assert.equal(readWorkspaceVersion(fixture()), '0.1.0');
});

test('espelhos iguais à fonte não acusam divergência', () => {
  assert.deepEqual(checkVersions(fixture()), []);
});

subprocessTest('tauri.conf.json com version própria reprova: o instalador deixaria de herdar a fonte', () => {
  const root = fixture({}, { productName: 'AIMOB', version: '0.1.0' });
  assert.deepEqual(checkVersions(root), [
    { file: 'apps/desktop/src-tauri/tauri.conf.json', expected: '0.1.0', actual: '0.1.0' },
  ]);
  assert.equal(run(root, ['check']).status, 1);
});

subprocessTest('package.json divergente é apontado com o arquivo e as duas versões', () => {
  const root = fixture({ 'apps/web/package.json': '0.2.0' });
  assert.deepEqual(checkVersions(root), [
    { file: 'apps/web/package.json', expected: '0.1.0', actual: '0.2.0' },
  ]);
  const result = run(root, ['check']);
  assert.equal(result.status, 1);
  assert.match(result.stderr, /apps\/web\/package\.json/);
  assert.match(result.stderr, /0\.2\.0/);
});

subprocessTest('check passa quando tudo concorda', () => {
  const result = run(fixture(), ['check']);
  assert.equal(result.status, 0, result.stderr);
});

test('bump atualiza a fonte, os lockfiles e todos os espelhos de uma vez', () => {
  const root = fixture();
  bumpVersion(root, '1.2.3');
  assert.equal(readWorkspaceVersion(root), '1.2.3');
  assert.deepEqual(checkVersions(root), []);
  const lock = readFileSync(join(root, 'Cargo.lock'), 'utf8');
  assert.match(lock, /name = "aimob-core"\nversion = "1\.2\.3"/);
  // Dependências de registro (com `source`) não são do workspace e ficam como estão.
  assert.match(lock, /name = "serde"\nversion = "0\.1\.0"/);
  const cargo = readFileSync(join(root, 'Cargo.toml'), 'utf8');
  assert.match(cargo, /serde = \{ version = "=1\.0\.229"/);
  const bunLock = readFileSync(join(root, 'bun.lock'), 'utf8');
  assert.match(bunLock, /"name": "@aimob\/web",\n\s*"version": "1\.2\.3"/);
  // Pacotes instalados ficam fora da seção de workspaces e não mudam.
  assert.match(bunLock, /"name": "yocto",\n\s*"version": "0\.1\.0"/);
  const web = readFileSync(join(root, 'apps/web/package.json'), 'utf8');
  assert.equal(web, packageJson('1.2.3'));
});

subprocessTest('bump recusa versão fora do SemVer simples e não toca em nada', () => {
  const root = fixture();
  for (const invalid of ['1.2', 'v1.2.3', '2026-12-10', '1.2.3+abc', '01.2.3']) {
    const result = run(root, ['bump', invalid]);
    assert.equal(result.status, 1, invalid);
    assert.match(result.stderr, /SemVer/);
  }
  assert.equal(readWorkspaceVersion(root), '0.1.0');
});

subprocessTest('bump aceita pré-lançamento SemVer', () => {
  const root = fixture();
  const result = run(root, ['bump', '0.2.0-rc.1']);
  assert.equal(result.status, 0, result.stderr);
  assert.equal(readWorkspaceVersion(root), '0.2.0-rc.1');
});

subprocessTest('comando desconhecido explica o uso', () => {
  const result = run(fixture(), ['publicar']);
  assert.equal(result.status, 1);
  assert.match(result.stderr, /Uso:/);
});
