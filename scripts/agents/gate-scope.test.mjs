import { test } from 'bun:test';
import assert from 'node:assert/strict';
import { ciScopeOf, JS, lanesFor, RUST, scopeOf, smokeTrigger } from './gate-scope.mjs';

const BOTH = [JS, RUST];

test('cada caminho cai na trilha de quem o lê', () => {
  for (const [path, lanes] of [
    // Documentação e configuração de agentes não rodam trilha.
    ['README.md', []],
    ['docs/adr/0048-qualquer.md', []],
    ['docs/agents/local-workflow.md', []],
    ['protocols/ipc/0.1.0/README.md', []],
    ['.claude/skills/tdd/SKILL.md', []],
    ['.github/pull_request_template.md', []],
    ['skills-lock.json', []],
    // Dados lidos por testes do Rust ficam com a trilha Rust, mesmo fora de `crates/`.
    ['test/fixtures/amostra-referencia-30.json', BOTH],
    ['crates/aimob-core/src/lib.rs', [RUST]],
    ['apps/desktop/src-tauri/tauri.conf.json', [RUST]],
    // A árvore de assurance é recalculada nos dois runtimes.
    ['assurance/manifest.json', BOTH],
    ['assurance/golden/direct_comparative_linear/1.1.0.json', BOTH],
    ['normative/profiles/NBR14653-2-2011.v5.json', [RUST]],
    ['Cargo.lock', [RUST]],
    ['apps/web/src/App.tsx', [JS]],
    ['scripts/agents/verify-local.mjs', [JS]],
    ['bun.lock', [JS]],
    // Compartilhados pelas duas linguagens.
    ['packages/contracts/src/index.ts', BOTH],
    ['protocols/ipc/0.1.0/wire-fixtures.json', BOTH],
    ['test/fixtures/terreno-referencia.json', BOTH],
    ['scripts/runtime/reference-campaign.mjs', BOTH],
    ['scripts/testing/subprocess.mjs', BOTH],
    ['scripts/testing/subprocess.test.mjs', BOTH],
    ['package.json', BOTH],
    // Sem regra: as duas, por precaução.
    ['pasta-nova/arquivo.txt', BOTH],
  ]) {
    assert.deepEqual(lanesFor(path), lanes, path);
  }
});

test('o escopo registra, para cada trilha, o primeiro arquivo que a pediu', () => {
  const reasons = scopeOf(['README.md', 'apps/web/src/a.ts', 'crates/aimob-core/src/b.rs', 'apps/web/src/c.ts']);
  assert.deepEqual([...reasons], [[JS, 'apps/web/src/a.ts'], [RUST, 'crates/aimob-core/src/b.rs']]);
  assert.equal(scopeOf(['docs/x.md']).size, 0);
});

test('só mudança em apps/desktop ou apps/web pede o smoke e2e', () => {
  assert.equal(smokeTrigger(['README.md', 'apps/web/src/a.ts', 'apps/desktop/package.json']), 'apps/web/src/a.ts');
  assert.equal(smokeTrigger(['apps/desktop/src-tauri/src/lib.rs']), 'apps/desktop/src-tauri/src/lib.rs');
  for (const path of ['crates/aimob-core/src/lib.rs', 'packages/contracts/src/index.ts', 'scripts/e2e/smoke.mjs', 'docs/apps/web/x.txt', 'apps/web/README.md']) {
    assert.equal(smokeTrigger([path]), undefined, path);
  }
});

test('o smoke e2e não entra no escopo da CI', () => {
  for (const paths of [['apps/web/src/a.ts', 'apps/desktop/src-tauri/src/lib.rs'], ['.github/workflows/ci.yml'], null]) {
    assert.deepEqual([...ciScopeOf(paths).keys()].sort(), BOTH, String(paths));
  }
});

test('a CI segue o escopo local, mas um workflow mudado ou um diff desconhecido rodam as duas trilhas', () => {
  assert.deepEqual([...ciScopeOf(['README.md', 'apps/web/src/a.ts'])], [[JS, 'apps/web/src/a.ts']]);
  assert.equal(ciScopeOf(['.github/pull_request_template.md']).size, 0);
  assert.deepEqual([...ciScopeOf(['.github/workflows/ci.yml']).keys()], BOTH);
  assert.deepEqual([...ciScopeOf(null).keys()], BOTH);
});
