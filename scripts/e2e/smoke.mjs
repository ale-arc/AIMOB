// Teste de fumaça ponta a ponta do aplicativo empacotado (`bun run test:e2e`).
//
// Compila o executável de release com a feature `e2e` num diretório de destino próprio
// (`target/e2e`, para nunca se confundir com o build distribuível), sobe o `tauri-driver` e roda
// o roteiro com dados, diálogos e perfil da WebView2 num diretório temporário isolado.
// Opções: `--smoke` roda só o começo do roteiro (o que o gate local usa); `--no-build` reaproveita
// o executável já compilado.
// Pré-requisitos e variáveis: docs/agents/local-workflow.md, seção "Teste de fumaça".

import { spawn, spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, rmSync } from 'node:fs';
import { createServer } from 'node:net';
import { homedir, tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { locateEdgeDriver } from './edge-driver.mjs';
import { runJourney, runReopening, runSmoke } from './journey.mjs';
import { plantOrphan } from './opening-sweep.mjs';
import { startSession, waitFor } from './webdriver.mjs';

const root = fileURLToPath(new URL('../../', import.meta.url));
const targetDir = join(root, 'target', 'e2e');
const application = join(targetDir, 'release', 'aimob-desktop.exe');
const fixturesDir = fileURLToPath(new URL('./fixtures/', import.meta.url));

function fail(message) {
  console.error(`\n${message}`);
  process.exit(1);
}

function build() {
  console.log('Compilando o executável de release com a feature e2e (sem empacotar nem assinar)…');
  const result = spawnSync(
    'bun',
    ['run', 'tauri', 'build', '--no-bundle', '--no-sign', '--ci', '--features', 'e2e'],
    { cwd: join(root, 'apps', 'desktop'), stdio: 'inherit', env: { ...process.env, CARGO_TARGET_DIR: targetDir } },
  );
  if (result.error || result.status !== 0) fail(`Build do aplicativo falhou: ${result.error?.message ?? result.status}`);
}

function tauriDriverPath() {
  if (process.env.AIMOB_TAURI_DRIVER) return process.env.AIMOB_TAURI_DRIVER;
  const cargoBin = join(homedir(), '.cargo', 'bin', 'tauri-driver.exe');
  return existsSync(cargoBin) ? cargoBin : 'tauri-driver';
}

function freePort() {
  return new Promise((resolve, reject) => {
    const server = createServer();
    server.unref();
    server.on('error', reject);
    server.listen(0, '127.0.0.1', () => {
      const { port } = server.address();
      server.close(() => resolve(port));
    });
  });
}

/** O `tauri-driver` abre o `msedgedriver`, que abre o app: encerra a árvore inteira. */
function stopTree(child) {
  if (!child?.pid || child.exitCode !== null) return;
  spawnSync('taskkill', ['/pid', String(child.pid), '/T', '/F'], { stdio: 'ignore' });
}

async function startDriver(sandbox, edgeDriver) {
  const [port, nativePort] = [await freePort(), await freePort()];
  const args = ['--port', String(port), '--native-port', String(nativePort), '--native-driver', edgeDriver];
  const driver = spawn(tauriDriverPath(), args, {
    stdio: ['ignore', 'inherit', 'inherit'],
    // O app herda o ambiente do driver: é assim que o diretório isolado chega a ele.
    env: {
      ...process.env,
      AIMOB_E2E_DATA_DIR: sandbox.data,
      AIMOB_E2E_DIALOG_DIR: sandbox.dialogs,
      WEBVIEW2_USER_DATA_FOLDER: sandbox.webview,
    },
  });
  const spawnError = new Promise((_, reject) => driver.once('error', reject));
  const base = `http://127.0.0.1:${port}`;
  await Promise.race([
    spawnError,
    waitFor('o tauri-driver responder', async () => (await fetch(`${base}/status`)).ok, { timeoutMs: 20_000 }),
  ]).catch(error => {
    stopTree(driver);
    throw new Error(`tauri-driver não iniciou: ${error.message}`);
  });
  return { driver, base };
}

function createSandbox() {
  const dir = mkdtempSync(join(tmpdir(), 'aimob-e2e-'));
  const sandbox = { dir, data: join(dir, 'data'), dialogs: join(dir, 'dialogs'), webview: join(dir, 'webview') };
  for (const path of [sandbox.data, sandbox.dialogs, sandbox.webview]) mkdirSync(path);
  return sandbox;
}

async function main() {
  if (process.platform !== 'win32') fail('O teste de fumaça usa a WebView2 e o msedgedriver: só roda no Windows.');
  const args = process.argv.slice(2);
  const unknown = args.filter(arg => !['--smoke', '--no-build'].includes(arg));
  if (unknown.length) fail(`Opção desconhecida: ${unknown.join(' ')}. Use --smoke para o roteiro curto e --no-build para reaproveitar o build.`);

  const smokeOnly = args.includes('--smoke');
  const title = smokeOnly ? 'Smoke' : 'Roteiro completo';

  // Antes do build, que leva minutos: sem um dos drivers, a falha aparece logo.
  if (spawnSync(tauriDriverPath(), ['--help'], { stdio: 'ignore' }).error) {
    fail('tauri-driver não encontrado. Instale-o com `cargo install tauri-driver --locked` ou indique-o em AIMOB_TAURI_DRIVER.');
  }
  const edgeDriver = await locateEdgeDriver().catch(error => fail(error.message));

  if (!args.includes('--no-build')) build();
  if (!existsSync(application)) fail(`Executável ausente em ${application}; rode sem --no-build.`);

  const sandbox = createSandbox();
  console.log(`Diretório isolado do teste: ${sandbox.dir}`);
  const started = Date.now();
  let driver;
  let session;
  let passed = false;
  try {
    const running = await startDriver(sandbox, edgeDriver);
    driver = running.driver;
    session = await startSession(running.base, application);
    await session.setScriptTimeout(120_000);
    if (smokeOnly) await runSmoke(session, { fixturesDir, dataDir: sandbox.data });
    else {
      const journey = await runJourney(session, { fixturesDir, dialogDir: sandbox.dialogs });
      await session.close();
      plantOrphan(sandbox.data);
      session = await startSession(running.base, application);
      await runReopening(session, { dataDir: sandbox.data, ...journey });
    }
    passed = true;
  } finally {
    await session?.close().catch(() => undefined);
    stopTree(driver);
    const seconds = ((Date.now() - started) / 1000).toFixed(1);
    if (passed) {
      rmSync(sandbox.dir, { recursive: true, force: true, maxRetries: 5, retryDelay: 500 });
      console.log(`\n${title} aprovado em ${seconds}s (depois do build).`);
    } else {
      console.error(`\n${title} reprovado em ${seconds}s. Dados do teste mantidos em ${sandbox.dir}.`);
    }
  }
}

main().catch(error => fail(error.stack ?? String(error)));
