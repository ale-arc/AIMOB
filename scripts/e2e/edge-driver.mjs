// Localiza o `msedgedriver` da mesma versão da WebView2 instalada e, se ele faltar, baixa-o do
// endereço oficial da Microsoft para `~/.aimob-e2e/<versão>/`. Versões diferentes deixam a sessão
// do WebDriver pendurada, por isso cada versão tem a sua pasta e nenhuma substitui outra.
//
// Duas conferências antes de o executável entrar no cache: o MD5 do pacote, que a Microsoft publica
// nos cabeçalhos do download e acusa transferência corrompida, e a assinatura Authenticode do
// executável, que prova a origem. Não há SHA-256 publicado para este pacote.

import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, mkdtempSync, renameSync, rmSync, writeFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { dirname, join } from 'node:path';

const DOWNLOAD_HOST = 'https://msedgedriver.microsoft.com';
const DOWNLOAD_TIMEOUT_MS = 180_000;
const EXECUTABLE = 'msedgedriver.exe';
const MANUAL_HINT = 'Para usar um driver já baixado, indique-o em AIMOB_MSEDGEDRIVER.';

// Chaves documentadas pela Microsoft para detectar a WebView2 Evergreen: instalação por máquina
// (Windows de 64 e de 32 bits) e por usuário.
const WEBVIEW2_CLIENT = 'Microsoft\\EdgeUpdate\\Clients\\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}';
const WEBVIEW2_KEYS = ['HKLM\\SOFTWARE\\WOW6432Node', 'HKLM\\SOFTWARE', 'HKCU\\Software'].map(root => `${root}\\${WEBVIEW2_CLIENT}`);

/** Versão na saída do `reg query`; `null` sem valor ou com `0.0.0.0`, que marca a WebView2 removida. */
export function parseRegistryVersion(output) {
  const version = /\bpv\s+REG_SZ\s+(\d+(?:\.\d+){3})\s*$/m.exec(output ?? '')?.[1];
  return version && version !== '0.0.0.0' ? version : null;
}

function installedWebView2Version() {
  for (const key of WEBVIEW2_KEYS) {
    const version = parseRegistryVersion(spawnSync('reg', ['query', key, '/v', 'pv'], { encoding: 'utf8' }).stdout);
    if (version) return version;
  }
  throw new Error('WebView2 não encontrada no registro do Windows; instale o WebView2 Runtime da Microsoft.');
}

/** Baixa o pacote inteiro para a memória: nada toca o disco antes de o MD5 conferir. */
async function downloadPackage(url, fetchPackage) {
  let response;
  let bytes;
  try {
    response = await fetchPackage(url, { signal: AbortSignal.timeout(DOWNLOAD_TIMEOUT_MS) });
    if (response.ok) bytes = Buffer.from(await response.arrayBuffer());
  } catch (error) {
    throw new Error(`Falha de rede ao baixar ${url}: ${error.message}. ${MANUAL_HINT}`, { cause: error });
  }
  if (!bytes) throw new Error(`O download de ${url} respondeu HTTP ${response.status}. ${MANUAL_HINT}`);

  // A CDN monta a resposta por faixas, e aí o MD5 do arquivo inteiro vem no cabeçalho do Azure.
  const expected = response.headers.get('x-ms-blob-content-md5') ?? response.headers.get('content-md5');
  if (!expected) throw new Error(`O download de ${url} veio sem o MD5 do arquivo, e o pacote não pode ser conferido. ${MANUAL_HINT}`);
  const actual = createHash('md5').update(bytes).digest('base64');
  if (actual !== expected) {
    throw new Error(`O hash do pacote ${url} não confere: esperado ${expected}, recebido ${actual}. Nada foi gravado; tente de novo.`);
  }
  return bytes;
}

function extractExecutable(archive, directory) {
  // O tar do Windows lê zip; o do Git Bash, que pode vir antes no PATH, não.
  const tar = join(process.env.SystemRoot ?? 'C:\\Windows', 'System32', 'tar.exe');
  const result = spawnSync(tar, ['-xf', archive, '-C', directory, EXECUTABLE], { encoding: 'utf8' });
  if (result.error || result.status !== 0) {
    throw new Error(`Não foi possível extrair ${EXECUTABLE} do pacote: ${result.error?.message ?? result.stderr.trim()}`);
  }
}

/** Recusa o executável sem assinatura Authenticode válida da Microsoft. */
function assertMicrosoftSignature(path) {
  // O caminho vai pelo ambiente para não precisar de escape. O PSModulePath herdado de um
  // PowerShell 7 impede o Windows PowerShell de carregar o módulo do Get-AuthenticodeSignature.
  const env = Object.fromEntries(Object.entries(process.env).filter(([name]) => name.toLowerCase() !== 'psmodulepath'));
  const script = '$s = Get-AuthenticodeSignature -LiteralPath $env:AIMOB_SIGNED_FILE; "$($s.Status)|$($s.SignerCertificate.Subject)"';
  const result = spawnSync('powershell.exe', ['-NoProfile', '-NonInteractive', '-Command', script], {
    encoding: 'utf8',
    env: { ...env, AIMOB_SIGNED_FILE: path },
  });
  const signature = result.stdout?.trim() ?? '';
  if (!/^Valid\|(.*, )?O=Microsoft Corporation(,|$)/.test(signature)) {
    throw new Error(`O ${EXECUTABLE} baixado não tem assinatura válida da Microsoft (${signature || result.error?.message || result.stderr?.trim()}).`);
  }
}

/**
 * Caminho do `msedgedriver` a usar: `AIMOB_MSEDGEDRIVER`, o do cache ou um recém-baixado.
 * As dependências externas entram por parâmetro só para os testes.
 */
export async function locateEdgeDriver({
  override = process.env.AIMOB_MSEDGEDRIVER,
  cacheDir = join(homedir(), '.aimob-e2e'),
  webView2Version = installedWebView2Version,
  fetchPackage = fetch,
  assertSignature = assertMicrosoftSignature,
  log = console.log,
} = {}) {
  if (override) {
    if (!existsSync(override)) throw new Error(`AIMOB_MSEDGEDRIVER aponta para um arquivo que não existe: ${override}`);
    return override;
  }
  const version = webView2Version();
  const driver = join(cacheDir, version, EXECUTABLE);
  if (existsSync(driver)) return driver;

  log(`Baixando o msedgedriver ${version}, a versão da WebView2 instalada…`);
  const bytes = await downloadPackage(`${DOWNLOAD_HOST}/${version}/edgedriver_win64.zip`, fetchPackage);
  // O executável só aparece no lugar definitivo já conferido: o preparo corre ao lado, no mesmo
  // volume, e entra por renomeação.
  mkdirSync(cacheDir, { recursive: true });
  const scratch = mkdtempSync(join(cacheDir, '.preparo-'));
  try {
    const archive = join(scratch, 'pacote.zip');
    const ready = join(scratch, EXECUTABLE);
    writeFileSync(archive, bytes);
    extractExecutable(archive, scratch);
    assertSignature(ready);
    mkdirSync(dirname(driver), { recursive: true });
    try {
      renameSync(ready, driver);
    } catch (error) {
      // Outro gate pode ter instalado a mesma versão enquanto este baixava.
      if (!existsSync(driver)) throw new Error(`Não foi possível gravar ${driver}: ${error.message}. Tente de novo.`, { cause: error });
    }
  } finally {
    rmSync(scratch, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
  }
  log(`msedgedriver ${version} conferido (MD5 do pacote e assinatura da Microsoft) em ${driver}`);
  return driver;
}
