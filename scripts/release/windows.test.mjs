import { afterEach, test } from 'bun:test';
import assert from 'node:assert/strict';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import {
  buildManifest,
  DEFAULT_TIMESTAMP_URL,
  describeCommand,
  findSigntool,
  planRelease,
  run,
  SECRET_FLAGS,
  signArguments,
  signCommand,
  UPDATER_PLATFORM,
} from './windows.mjs';

const SIGNTOOL = 'C:/Program Files (x86)/Windows Kits/10/bin/10.0.26100.0/x64/signtool.exe';
const UPDATER = {
  AIMOB_UPDATER_PUBKEY: 'chave-publica',
  AIMOB_UPDATER_ENDPOINT: 'https://example.com/aimob/latest.json',
  AIMOB_RELEASE_BASE_URL: 'https://example.com/aimob/download/',
  TAURI_SIGNING_PRIVATE_KEY: 'chave-privada',
};
const temporary = [];

afterEach(() => {
  for (const dir of temporary.splice(0)) rmSync(dir, { recursive: true, force: true });
});

test('sem certificado o release recusa, salvo com --unsigned', () => {
  const refused = planRelease({ env: {}, args: [], signtool: SIGNTOOL });
  assert.match(refused.errors.join('\n'), /Nenhum certificado/);

  const unsigned = planRelease({ env: {}, args: ['--unsigned'], signtool: null });
  assert.deepEqual(unsigned.errors, []);
  assert.equal(unsigned.signing, false);
  assert.equal(unsigned.updater, false);
  assert.deepEqual(unsigned.configOverride, {
    bundle: { createUpdaterArtifacts: false, windows: {} },
  });
});

test('o Tauri assina cada binário por este script, que assina e confere', () => {
  const env = { AIMOB_SIGN_CERT_THUMBPRINT: 'AB CD 12' };
  const plan = planRelease({ env, args: [], signtool: SIGNTOOL });
  assert.deepEqual(plan.errors, []);
  const command = plan.configOverride.bundle.windows.signCommand;
  assert.equal(command.cmd, process.execPath);
  assert.deepEqual(command.args.slice(1), ['--sign-file', '%1']);
  assert.match(command.args[0], /windows\.mjs$/);
  assert.deepEqual(signCommand('bun.exe', 'C:/repo/windows.mjs'), {
    cmd: 'bun.exe',
    args: ['C:/repo/windows.mjs', '--sign-file', '%1'],
  });
});

test('certificado do repositório do Windows assina por impressão digital com carimbo de tempo', () => {
  const args = signArguments({ AIMOB_SIGN_CERT_THUMBPRINT: 'AB CD 12' }, 'C:/out/app.exe');
  assert.deepEqual(args, [
    'sign', '/fd', 'SHA256', '/td', 'SHA256', '/tr', DEFAULT_TIMESTAMP_URL,
    '/sha1', 'ABCD12', 'C:/out/app.exe',
  ]);
});

test('certificado .pfx passa arquivo, senha e o carimbo de tempo escolhido', () => {
  const args = signArguments(
    {
      AIMOB_SIGN_PFX: ' C:/certs/aimob.pfx ',
      AIMOB_SIGN_PFX_PASSWORD: 'segredo',
      AIMOB_SIGN_TIMESTAMP_URL: 'http://timestamp.example.com',
    },
    'C:/out/app.exe',
  );
  assert.deepEqual(args, [
    'sign', '/fd', 'SHA256', '/td', 'SHA256', '/tr', 'http://timestamp.example.com',
    '/f', 'C:/certs/aimob.pfx', '/p', 'segredo', 'C:/out/app.exe',
  ]);
});

test('o log do signtool mascara a senha do .pfx, que segue intacta para o processo', () => {
  const password = 'senha-do-pfx-123';
  const args = signArguments(
    { AIMOB_SIGN_PFX: 'C:/certs/aimob.pfx', AIMOB_SIGN_PFX_PASSWORD: password },
    'C:/out/app.exe',
  );
  const lines = [];
  const calls = [];
  const status = run(SIGNTOOL, args, {}, {
    log: line => lines.push(line),
    spawn: (command, spawnedArgs, options) => {
      calls.push({ command, args: spawnedArgs, options });
      return { status: 0 };
    },
  });

  assert.equal(status, 0);
  assert.equal(lines.length, 1);
  assert.ok(!lines[0].includes(password), `a senha vazou no log: ${lines[0]}`);
  assert.match(lines[0], /\/p \*\*\* C:\/out\/app\.exe$/);
  assert.equal(calls.length, 1);
  assert.equal(calls[0].command, SIGNTOOL);
  assert.deepEqual(calls[0].args, args);
  assert.ok(calls[0].args.includes(password));
});

test('a máscara vale para toda flag secreta, sem caixa, e só para o valor seguinte', () => {
  assert.ok(SECRET_FLAGS.has('/p'));
  assert.equal(
    describeCommand('C:/sdk/signtool.exe', ['sign', '/P', 'x', '/f', 'a.pfx', 'app.exe']),
    '> signtool.exe sign /P *** /f a.pfx app.exe',
  );
  assert.equal(
    describeCommand('C:/sdk/signtool.exe', ['verify', '/pa', 'app.exe']),
    '> signtool.exe verify /pa app.exe',
  );
});

test('combinações incoerentes de assinatura são recusadas', () => {
  const both = planRelease({
    env: { AIMOB_SIGN_CERT_THUMBPRINT: 'AB', AIMOB_SIGN_PFX: 'a.pfx' },
    args: [],
    signtool: SIGNTOOL,
  });
  assert.match(both.errors.join('\n'), /não os dois/);

  const contradictory = planRelease({
    env: { AIMOB_SIGN_CERT_THUMBPRINT: 'AB' },
    args: ['--unsigned'],
    signtool: SIGNTOOL,
  });
  assert.match(contradictory.errors.join('\n'), /--unsigned com certificado/);

  const noTool = planRelease({ env: { AIMOB_SIGN_CERT_THUMBPRINT: 'AB' }, args: [], signtool: null });
  assert.match(noTool.errors.join('\n'), /signtool\.exe não encontrado/);
});

test('updater é tudo ou nada, com URLs https', () => {
  const half = planRelease({
    env: { AIMOB_UPDATER_PUBKEY: 'chave' },
    args: ['--unsigned'],
    signtool: null,
  });
  assert.match(half.errors.join('\n'), /pela metade; falta: AIMOB_UPDATER_ENDPOINT, AIMOB_RELEASE_BASE_URL, TAURI_SIGNING_PRIVATE_KEY/);

  const insecure = planRelease({
    env: { ...UPDATER, AIMOB_UPDATER_ENDPOINT: 'http://example.com/latest.json' },
    args: ['--unsigned'],
    signtool: null,
  });
  assert.match(insecure.errors.join('\n'), /AIMOB_UPDATER_ENDPOINT precisa ser uma URL https/);

  const complete = planRelease({ env: UPDATER, args: ['--unsigned'], signtool: null });
  assert.deepEqual(complete.errors, []);
  assert.equal(complete.updater, true);
  assert.equal(complete.configOverride.bundle.createUpdaterArtifacts, true);
  assert.deepEqual(complete.configOverride.plugins, { updater: { pubkey: 'chave-publica' } });
});

test('manifesto aponta o instalador e leva a assinatura do updater', () => {
  const manifest = buildManifest({
    version: '0.2.0',
    notes: 'Correções do laudo.',
    pubDate: '2026-12-11T12:00:00.000Z',
    signature: 'YXNzaW5hdHVyYQ==\n',
    installerName: 'AIMOB_0.2.0_x64-setup.exe',
    baseUrl: 'https://example.com/aimob/download/',
  });
  assert.deepEqual(manifest, {
    version: '0.2.0',
    notes: 'Correções do laudo.',
    pub_date: '2026-12-11T12:00:00.000Z',
    platforms: {
      [UPDATER_PLATFORM]: {
        signature: 'YXNzaW5hdHVyYQ==',
        url: 'https://example.com/aimob/download/AIMOB_0.2.0_x64-setup.exe',
      },
    },
  });
});

test('encontra o signtool mais novo do Windows SDK ou o indicado', () => {
  const kits = mkdtempSync(join(tmpdir(), 'aimob-kits-'));
  temporary.push(kits);
  for (const version of ['10.0.9600.0', '10.0.26100.0', '10.0.17134.0']) {
    mkdirSync(join(kits, version, 'x64'), { recursive: true });
  }
  writeFileSync(join(kits, '10.0.9600.0', 'x64', 'signtool.exe'), '');
  writeFileSync(join(kits, '10.0.17134.0', 'x64', 'signtool.exe'), '');
  assert.equal(findSigntool({}, kits), join(kits, '10.0.17134.0', 'x64', 'signtool.exe'));

  const explicit = join(kits, '10.0.9600.0', 'x64', 'signtool.exe');
  assert.equal(findSigntool({ AIMOB_SIGNTOOL: explicit }, kits), explicit);
  assert.equal(findSigntool({ AIMOB_SIGNTOOL: join(kits, 'ausente.exe') }, kits), null);
  assert.equal(findSigntool({}, join(kits, 'sem-sdk')), null);
});
