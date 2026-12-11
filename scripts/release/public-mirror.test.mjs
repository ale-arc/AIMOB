import { afterEach, test } from 'bun:test';
import assert from 'node:assert/strict';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { DENYLIST, findLeaks, parseArgs, PUBLIC_REMOTE, readDenylist, sameRemote } from './public-mirror.mjs';

const dirs = [];
afterEach(() => { for (const dir of dirs.splice(0)) rmSync(dir, { recursive: true, force: true }); });

function tree(files) {
  const dir = mkdtempSync(join(tmpdir(), 'aimob-mirror-test-'));
  dirs.push(dir);
  for (const [path, content] of Object.entries(files)) {
    mkdirSync(join(dir, path, '..'), { recursive: true });
    writeFileSync(join(dir, path), content);
  }
  return dir;
}

test('a lista ignora comentários e linhas vazias e normaliza a caixa', () => {
  assert.deepEqual(readDenylist('# comentário\r\n\nAcme Ltda\n  segredo  \n'), ['acme ltda', 'segredo']);
});

test('acha o termo sem distinguir caixa e aponta o caminho relativo', () => {
  const dir = tree({ 'docs/a.md': 'Laudo da ACME LTDA', 'src/b.ts': 'nada aqui', 'c.json': '{"x":"segredo"}' });
  const leaks = findLeaks(dir, ['acme ltda', 'segredo']).sort((a, b) => a.path.localeCompare(b.path));
  assert.deepEqual(leaks, [{ path: 'c.json', term: 'segredo' }, { path: 'docs/a.md', term: 'acme ltda' }]);
});

test('não varre binários nem o diretório .git', () => {
  const dir = tree({ '.git/config': 'segredo', 'icone.png': Buffer.from([0x89, 0, 0x73, 0x65, 0x67, 0x72, 0x65, 0x64, 0x6f]) });
  writeFileSync(join(dir, 'binario.bin'), Buffer.concat([Buffer.from('segredo'), Buffer.from([0])]));
  assert.deepEqual(findLeaks(dir, ['segredo']), []);
});

test('simulação é o padrão e as opções exigem valor', () => {
  assert.deepEqual(parseArgs([]), { push: false, ref: 'origin/main', message: null });
  assert.deepEqual(parseArgs(['--push', '--ref', 'abc', '--message', 'm']), { push: true, ref: 'abc', message: 'm' });
  assert.throws(() => parseArgs(['--ref']), /exige um valor/);
  assert.throws(() => parseArgs(['--force']), /desconhecida/);
});

test('reconhece o remoto público com ou sem .git e em outra caixa', () => {
  assert.ok(sameRemote('https://github.com/ALE-ARC/aimob/', PUBLIC_REMOTE));
  assert.ok(!sameRemote('https://github.com/ale-arc/aimob-privado.git', PUBLIC_REMOTE));
});

test('a lista de termos fica fora da exportação pública', () => {
  const attributes = readFileSync(resolve(import.meta.dir, '../../.gitattributes'), 'utf8');
  assert.match(attributes, new RegExp(`^${DENYLIST.replaceAll('.', '\\.')} export-ignore$`, 'm'));
});
