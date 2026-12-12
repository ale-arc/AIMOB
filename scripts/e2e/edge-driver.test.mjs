import { afterAll, test } from 'bun:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { runSync, SUBPROCESS_TEST_TIMEOUT, subprocessTest } from '../testing/subprocess.mjs';
import { locateEdgeDriver, parseRegistryVersion } from './edge-driver.mjs';

const VERSION = '159.0.4402.55';
const root = mkdtempSync(join(tmpdir(), 'aimob-edge-driver-'));
afterAll(() => rmSync(root, { recursive: true, force: true }), SUBPROCESS_TEST_TIMEOUT);

const md5 = bytes => createHash('md5').update(bytes).digest('base64');
const respond = (bytes, headers) => async () => new Response(bytes, { headers });
const cache = () => mkdtempSync(join(root, 'cache-'));
const offline = async () => {
  throw new Error('a rede não devia ser usada');
};
const locate = options =>
  locateEdgeDriver({ override: undefined, webView2Version: () => VERSION, fetchPackage: offline, assertSignature: () => {}, log: () => {}, ...options });

// Um pacote com o mesmo formato do oficial: o executável na raiz do zip.
function driverPackage() {
  const source = mkdtempSync(join(root, 'pacote-'));
  writeFileSync(join(source, 'msedgedriver.exe'), 'driver de teste');
  const tar = join(process.env.SystemRoot, 'System32', 'tar.exe');
  const result = runSync(tar, ['-a', '-cf', 'pacote.zip', 'msedgedriver.exe'], { cwd: source });
  assert.equal(result.status, 0, result.stderr);
  return readFileSync(join(source, 'pacote.zip'));
}

test('lê a versão da WebView2 na saída do reg query e ignora valor ausente ou zerado', () => {
  assert.equal(parseRegistryVersion(`\r\nHKEY_LOCAL_MACHINE\\SOFTWARE\\X\r\n    pv    REG_SZ    ${VERSION}\r\n\r\n`), VERSION);
  assert.equal(parseRegistryVersion('    pv    REG_SZ    0.0.0.0\r\n'), null);
  assert.equal(parseRegistryVersion('    pv    REG_SZ    \r\n'), null);
  assert.equal(parseRegistryVersion(null), null);
});

test('AIMOB_MSEDGEDRIVER tem precedência sobre o cache, e um caminho inexistente é recusado', async () => {
  const cacheDir = cache();
  mkdirSync(join(cacheDir, VERSION));
  writeFileSync(join(cacheDir, VERSION, 'msedgedriver.exe'), 'do cache');
  const override = join(cacheDir, 'indicado.exe');
  await assert.rejects(locate({ cacheDir, override }), /AIMOB_MSEDGEDRIVER aponta para um arquivo que não existe/);
  writeFileSync(override, 'indicado');
  assert.equal(await locate({ cacheDir, override }), override);
  assert.equal(await locate({ cacheDir }), join(cacheDir, VERSION, 'msedgedriver.exe'));
});

test('um driver solto na raiz do cache, de versão desconhecida, não é usado nem alterado', async () => {
  const cacheDir = cache();
  const loose = join(cacheDir, 'msedgedriver.exe');
  writeFileSync(loose, 'antigo');
  await assert.rejects(locate({ cacheDir }), /Falha de rede/);
  assert.equal(readFileSync(loose, 'utf8'), 'antigo');
  assert.deepEqual(readdirSync(cacheDir), ['msedgedriver.exe']);
});

subprocessTest('baixa a versão da WebView2 do endereço oficial e reaproveita o cache na vez seguinte', async () => {
  const cacheDir = join(cache(), 'ainda-nao-existe');
  const bytes = driverPackage();
  const requested = [];
  const driver = await locate({
    cacheDir,
    fetchPackage: async url => {
      requested.push(url);
      return respond(bytes, { 'x-ms-blob-content-md5': md5(bytes) })();
    },
  });
  assert.deepEqual(requested, [`https://msedgedriver.microsoft.com/${VERSION}/edgedriver_win64.zip`]);
  assert.equal(driver, join(cacheDir, VERSION, 'msedgedriver.exe'));
  assert.equal(readFileSync(driver, 'utf8'), 'driver de teste');
  assert.deepEqual(readdirSync(cacheDir), [VERSION]);
  assert.deepEqual(readdirSync(join(cacheDir, VERSION)), ['msedgedriver.exe']);
  assert.equal(await locate({ cacheDir }), driver);
});

subprocessTest('a pasta da versão sem o executável, como depois de uma quarentena, é preenchida de novo', async () => {
  const cacheDir = cache();
  mkdirSync(join(cacheDir, VERSION));
  const bytes = driverPackage();
  const driver = await locate({ cacheDir, fetchPackage: respond(bytes, { 'content-md5': md5(bytes) }) });
  assert.equal(readFileSync(driver, 'utf8'), 'driver de teste');
});

// Cada falha diz a causa e deixa o cache como estava.
for (const [title, fetchPackage, message] of [
  ['rede indisponível', async () => { throw new Error('getaddrinfo ENOTFOUND'); }, /Falha de rede ao baixar https:.*ENOTFOUND.*AIMOB_MSEDGEDRIVER/],
  ['versão não publicada', async () => new Response('', { status: 404 }), /respondeu HTTP 404/],
  ['resposta sem hash', respond('pacote', {}), /veio sem o MD5 do arquivo/],
  ['hash divergente', respond('pacote corrompido', { 'x-ms-blob-content-md5': md5('pacote') }), /não confere: esperado .*, recebido /],
]) {
  test(`${title}: mensagem clara e nenhum arquivo no cache`, async () => {
    const cacheDir = cache();
    await assert.rejects(locate({ cacheDir, fetchPackage }), message);
    assert.deepEqual(readdirSync(cacheDir), []);
  });
}

subprocessTest('pacote íntegro com executável sem assinatura da Microsoft é recusado e não fica no cache', async () => {
  const cacheDir = cache();
  const bytes = driverPackage();
  const fetchPackage = respond(bytes, { 'content-md5': md5(bytes) });
  // `undefined` aciona a conferência real da assinatura.
  await assert.rejects(locate({ cacheDir, fetchPackage, assertSignature: undefined }), /não tem assinatura válida da Microsoft/);
  assert.equal(existsSync(join(cacheDir, VERSION)), false);
  assert.deepEqual(readdirSync(cacheDir), []);
});
