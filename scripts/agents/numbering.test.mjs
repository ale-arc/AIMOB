import { afterEach, test } from 'bun:test';
import assert from 'node:assert/strict';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { runSync, subprocessTest } from '../testing/subprocess.mjs';
import { duplicateNumbers, unnumberedAdrs } from './numbering.mjs';

const sourceRoot = resolve(import.meta.dir, '../..');
const fixtures = [];
afterEach(() => {
  for (const root of fixtures.splice(0)) rmSync(root, { recursive: true, force: true });
});

const profile = (profileId, profileVersion) => JSON.stringify({ profileId, profileVersion });
const unique = {
  'docs/adr/0049-selo.md': '',
  'docs/adr/0050-pdf.md': '',
  'normative/profiles/NBR14653-2-2011.v4.json': profile('NBR14653-2', '2011.v4'),
  'normative/profiles/official-manifest.json': '{}',
  'normative/profiles/custom-manifest.json': '{}',
};
function fixture(files) {
  const root = mkdtempSync(join(tmpdir(), 'aimob-numbering-'));
  fixtures.push(root);
  for (const [path, contents] of Object.entries(files)) {
    mkdirSync(dirname(join(root, path)), { recursive: true });
    writeFileSync(join(root, path), contents);
  }
  return root;
}

test('números distintos passam, e os manifestos não contam como perfil', () => {
  assert.deepEqual(duplicateNumbers(fixture(unique)), []);
});

test('dois ADRs com o mesmo número e nomes diferentes são acusados', () => {
  assert.deepEqual(duplicateNumbers(fixture({ ...unique, 'docs/adr/0050-conclusao.md': '' })), [
    { id: 'ADR 0050', files: ['docs/adr/0050-conclusao.md', 'docs/adr/0050-pdf.md'] },
  ]);
});

test('um ADR sem número legível no nome é acusado', () => {
  assert.deepEqual(unnumberedAdrs(fixture(unique)), []);
  assert.deepEqual(unnumberedAdrs(fixture({ ...unique, 'docs/adr/0050_conclusao.md': '' })), ['docs/adr/0050_conclusao.md']);
});

test('dois perfis com a mesma norma e versão são acusados pelo conteúdo, não pelo nome', () => {
  assert.deepEqual(duplicateNumbers(fixture({ ...unique, 'normative/profiles/copia.json': profile('NBR14653-2', '2011.v4') })), [
    { id: 'perfil NBR14653-2 2011.v4', files: ['normative/profiles/NBR14653-2-2011.v4.json', 'normative/profiles/copia.json'] },
  ]);
});

subprocessTest('o comando sai com erro e nomeia os arquivos', () => {
  const check = root => runSync(process.execPath, [join(sourceRoot, 'scripts/agents/numbering.mjs')], { cwd: root });
  assert.equal(check(fixture(unique)).status, 0);
  const failed = check(fixture({ ...unique, 'docs/adr/0050-conclusao.md': '' }));
  assert.equal(failed.status, 1);
  assert.match(failed.stderr, /ADR 0050 repetido: docs\/adr\/0050-conclusao\.md, docs\/adr\/0050-pdf\.md/);
  assert.equal(check(fixture({ ...unique, 'docs/adr/50-conclusao.md': '' })).status, 1);
});
