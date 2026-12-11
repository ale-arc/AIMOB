// Release local do instalador Windows (#745). O GitHub Actions está desligado (AGENTS.md): compilar,
// assinar e montar o manifesto do updater acontecem nesta máquina, com credenciais que nunca entram
// no repositório. Uso: `bun run release:windows [--unsigned] [--notes <arquivo>]`.
//
// Assinatura Authenticode (executável e instalador, via `bundle.windows.signCommand` do Tauri):
//   AIMOB_SIGN_CERT_THUMBPRINT  impressão SHA-1 de um certificado no repositório do Windows; ou
//   AIMOB_SIGN_PFX              caminho de um .pfx, com AIMOB_SIGN_PFX_PASSWORD
//   AIMOB_SIGN_TIMESTAMP_URL    servidor RFC 3161 (padrão: DigiCert)
//   AIMOB_SIGNTOOL              caminho do signtool.exe (padrão: o mais novo do Windows SDK)
// Sem certificado o script recusa, a menos que `--unsigned` diga que o build não é distribuível.
//
// Updater (tudo ou nada):
//   AIMOB_UPDATER_PUBKEY        chave pública de `tauri signer generate`, embutida no binário
//   AIMOB_UPDATER_ENDPOINT      URL https do latest.json que o app consulta
//   AIMOB_RELEASE_BASE_URL      URL https onde o instalador ficará para download
//   TAURI_SIGNING_PRIVATE_KEY   chave privada (conteúdo ou caminho), com _PASSWORD se houver
// Sem nenhuma delas o build sai sem canal de atualização.

import { spawnSync } from 'node:child_process';
import { copyFileSync, existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { basename, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { readWorkspaceVersion } from './version.mjs';

export const DEFAULT_TIMESTAMP_URL = 'http://timestamp.digicert.com';
export const UPDATER_PLATFORM = 'windows-x86_64';
const PRODUCT_NAME = 'AIMOB';
const UPDATER_VARS = [
  'AIMOB_UPDATER_PUBKEY',
  'AIMOB_UPDATER_ENDPOINT',
  'AIMOB_RELEASE_BASE_URL',
  'TAURI_SIGNING_PRIVATE_KEY',
];

function present(env, name) {
  return typeof env[name] === 'string' && env[name].trim() !== '';
}

function isHttpsUrl(raw) {
  try {
    return new URL(raw).protocol === 'https:';
  } catch {
    return false;
  }
}

/** Argumentos do signtool para assinar `file` com o certificado do ambiente. */
export function signArguments(env, file) {
  const timestamp = present(env, 'AIMOB_SIGN_TIMESTAMP_URL')
    ? env.AIMOB_SIGN_TIMESTAMP_URL.trim()
    : DEFAULT_TIMESTAMP_URL;
  const common = ['sign', '/fd', 'SHA256', '/td', 'SHA256', '/tr', timestamp];
  if (present(env, 'AIMOB_SIGN_CERT_THUMBPRINT')) {
    return [...common, '/sha1', env.AIMOB_SIGN_CERT_THUMBPRINT.replace(/\s/g, ''), file];
  }
  const password = present(env, 'AIMOB_SIGN_PFX_PASSWORD') ? ['/p', env.AIMOB_SIGN_PFX_PASSWORD] : [];
  return [...common, '/f', env.AIMOB_SIGN_PFX.trim(), ...password, file];
}

/**
 * `bundle.windows.signCommand`: o Tauri chama este script para cada binário que assina
 * (executável, plugins e desinstalador do NSIS, instalador), trocando `%1` pelo caminho. O modo
 * `--sign-file` assina e confere com `signtool verify /pa` em seguida, então o executável que vai
 * dentro do instalador é verificado antes de ser empacotado.
 */
export function signCommand(runtime = process.execPath, script = fileURLToPath(import.meta.url)) {
  return { cmd: runtime, args: [script, '--sign-file', '%1'] };
}

/**
 * Decide o que este release faz a partir do ambiente e dos argumentos, sem tocar em nada.
 * Devolve `errors` quando a combinação não pode gerar um release coerente.
 */
export function planRelease({ env, args, signtool }) {
  const errors = [];
  const unsigned = args.includes('--unsigned');
  const hasThumbprint = present(env, 'AIMOB_SIGN_CERT_THUMBPRINT');
  const hasPfx = present(env, 'AIMOB_SIGN_PFX');
  const signing = hasThumbprint || hasPfx;

  if (hasThumbprint && hasPfx) {
    errors.push('Defina AIMOB_SIGN_CERT_THUMBPRINT ou AIMOB_SIGN_PFX, não os dois.');
  }
  if (signing && unsigned) {
    errors.push('--unsigned com certificado configurado: remova um dos dois.');
  }
  if (!signing && !unsigned) {
    errors.push(
      'Nenhum certificado de assinatura configurado (AIMOB_SIGN_CERT_THUMBPRINT ou AIMOB_SIGN_PFX). ' +
        'Para um build de teste não distribuível, rode com --unsigned.',
    );
  }
  if (signing && !signtool) {
    errors.push('signtool.exe não encontrado: instale o Windows SDK ou defina AIMOB_SIGNTOOL.');
  }

  const updaterSet = UPDATER_VARS.filter(name => present(env, name));
  const updater = updaterSet.length > 0;
  if (updater && updaterSet.length < UPDATER_VARS.length) {
    const missing = UPDATER_VARS.filter(name => !updaterSet.includes(name));
    errors.push(`Updater configurado pela metade; falta: ${missing.join(', ')}.`);
  }
  for (const name of ['AIMOB_UPDATER_ENDPOINT', 'AIMOB_RELEASE_BASE_URL']) {
    if (present(env, name) && !isHttpsUrl(env[name].trim())) {
      errors.push(`${name} precisa ser uma URL https.`);
    }
  }

  const windows = signing && signtool ? { signCommand: signCommand() } : {};
  const configOverride = { bundle: { createUpdaterArtifacts: updater, windows } };
  if (updater) {
    // A CLI confere a assinatura `.sig` que gera contra esta chave; sem ela o build reprova.
    configOverride.plugins = { updater: { pubkey: env.AIMOB_UPDATER_PUBKEY.trim() } };
  }
  return { errors, signing, updater, configOverride };
}

/** Manifesto estático do updater (`latest.json`) para o instalador assinado deste release. */
export function buildManifest({ version, notes, pubDate, signature, installerName, baseUrl }) {
  const base = baseUrl.trim().replace(/\/+$/, '');
  return {
    version,
    notes,
    pub_date: pubDate,
    platforms: {
      [UPDATER_PLATFORM]: {
        signature: signature.trim(),
        url: `${base}/${encodeURIComponent(installerName)}`,
      },
    },
  };
}

/** O signtool.exe mais novo do Windows SDK, ou o indicado em AIMOB_SIGNTOOL. */
export function findSigntool(env, kitsBin = 'C:/Program Files (x86)/Windows Kits/10/bin') {
  if (present(env, 'AIMOB_SIGNTOOL')) {
    return existsSync(env.AIMOB_SIGNTOOL) ? env.AIMOB_SIGNTOOL : null;
  }
  if (!existsSync(kitsBin)) return null;
  const versions = readdirSync(kitsBin)
    .filter(name => /^\d+(\.\d+)+$/.test(name))
    .sort((a, b) => a.localeCompare(b, 'en', { numeric: true }))
    .reverse();
  for (const version of versions) {
    const candidate = join(kitsBin, version, 'x64', 'signtool.exe');
    if (existsSync(candidate)) return candidate;
  }
  return null;
}

/** Flags cujo argumento seguinte é segredo (`signtool /p <senha>`); comparadas sem caixa. */
export const SECRET_FLAGS = new Set(['/p']);
const MASK = '***';

/** Linha de log do comando, com o valor de cada flag secreta trocado por `***`. */
export function describeCommand(command, args) {
  const shown = args.map((arg, index) =>
    index > 0 && SECRET_FLAGS.has(String(args[index - 1]).toLowerCase()) ? MASK : arg,
  );
  return `> ${basename(command)} ${shown.join(' ')}`;
}

/** Roda o comando com os argumentos intactos; só o log passa pela máscara. */
export function run(command, args, options = {}, { spawn = spawnSync, log = console.log } = {}) {
  log(describeCommand(command, args));
  const result = spawn(command, args, { stdio: 'inherit', ...options });
  if (result.error) throw result.error;
  return result.status ?? 1;
}

/** `signtool verify /pa`; uma assinatura que não valida reprova o release. */
function verifySignature(signtool, file) {
  if (run(signtool, ['verify', '/pa', file], { stdio: ['ignore', 'ignore', 'inherit'] }) !== 0) {
    throw new Error(`Assinatura Authenticode inválida em ${file}.`);
  }
  console.log(`Assinatura válida: ${file}`);
}

/** Modo `--sign-file`, chamado pelo Tauri para cada binário: assina e confere. */
function signFile(file) {
  const signtool = findSigntool(process.env);
  if (!file || !signtool) {
    console.error('Uso: windows.mjs --sign-file <arquivo>, com signtool.exe disponível.');
    return 1;
  }
  if (run(signtool, signArguments(process.env, file)) !== 0) {
    throw new Error(`signtool não assinou ${file}.`);
  }
  verifySignature(signtool, file);
  return 0;
}

function argValue(args, flag) {
  const index = args.indexOf(flag);
  return index >= 0 ? args[index + 1] : undefined;
}

function main(args) {
  if (args[0] === '--sign-file') return signFile(args[1]);
  const root = process.cwd();
  const env = process.env;
  const signtool = findSigntool(env);
  const plan = planRelease({ env, args, signtool });
  if (plan.errors.length > 0) {
    for (const error of plan.errors) console.error(error);
    return 1;
  }
  const notesFile = argValue(args, '--notes');
  if (plan.updater && !notesFile) {
    console.error('Com o updater ligado, informe as notas da versão: --notes <arquivo>.');
    return 1;
  }

  const version = readWorkspaceVersion(root);
  const outDir = join(root, 'target', 'release-windows', version);
  mkdirSync(outDir, { recursive: true });
  const overridePath = join(outDir, 'tauri.release.json');
  writeFileSync(overridePath, `${JSON.stringify(plan.configOverride, null, 2)}\n`);

  console.log(
    `Release ${version}: ${plan.signing ? 'assinado' : 'SEM assinatura (--unsigned)'}, ` +
      `${plan.updater ? 'com' : 'sem'} canal de atualização.`,
  );
  const status = run('bun', ['run', 'tauri', 'build', '--config', overridePath], {
    cwd: join(root, 'apps', 'desktop'),
  });
  if (status !== 0) return status;

  const releaseDir = join(root, 'target', 'release');
  const nsisDir = join(releaseDir, 'bundle', 'nsis');
  const installerName = `${PRODUCT_NAME}_${version}_x64-setup.exe`;
  const installer = join(nsisDir, installerName);
  if (!existsSync(installer)) {
    console.error(`Instalador não encontrado: ${installer}`);
    return 1;
  }
  // O executável em `target/release` volta ao original depois do empacotamento: o assinado é o
  // que está dentro do instalador, e ele já foi conferido no modo `--sign-file`.
  if (plan.signing) verifySignature(signtool, installer);
  copyFileSync(installer, join(outDir, installerName));

  if (plan.updater) {
    const signature = readFileSync(`${installer}.sig`, 'utf8');
    copyFileSync(`${installer}.sig`, join(outDir, `${installerName}.sig`));
    const manifest = buildManifest({
      version,
      notes: readFileSync(notesFile, 'utf8').trim(),
      pubDate: new Date().toISOString(),
      signature,
      installerName,
      baseUrl: env.AIMOB_RELEASE_BASE_URL,
    });
    writeFileSync(join(outDir, 'latest.json'), `${JSON.stringify(manifest, null, 2)}\n`);
  }

  console.log(`Artefatos em ${outDir}. Publique-os conforme o README (Release local).`);
  return 0;
}

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) {
  try {
    process.exit(main(process.argv.slice(2)));
  } catch (error) {
    console.error(error instanceof Error ? error.message : error);
    process.exit(1);
  }
}
