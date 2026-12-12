// Varredura de arquivos órfãos na abertura (#110, #137). O runtime simulado do Tauri não emite
// `on_page_load`: só o executável real mostra que a página carregada pede a varredura.

import { existsSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { waitFor } from './webdriver.mjs';

// O nome tem a forma de um blob, senão a varredura o ignora. A varredura segue a ordem
// de nomes de `LocalFsBlobStore::list`: quando este, o último, sai, os citados já foram julgados.
const ORPHAN_PATH = `sha256/${'f'.repeat(64)}.png`;

const blobFile = (dataDir, path) => join(dataDir, 'blobs', path);

/** Grava, com o aplicativo fechado, um blob que nenhum registro cita. */
export function plantOrphan(dataDir) {
  writeFileSync(blobFile(dataDir, ORPHAN_PATH), 'Arquivo órfão do teste de fumaça.', { flag: 'wx' });
}

/** Com o aplicativo aberto, espera o órfão sair e confere que os blobs citados ficaram. */
export async function assertOpeningSweep(dataDir, citedPaths) {
  await waitFor('a varredura da abertura remover o arquivo órfão', () => !existsSync(blobFile(dataDir, ORPHAN_PATH)));
  const missing = citedPaths.filter(path => !existsSync(blobFile(dataDir, path)));
  if (missing.length) throw new Error(`Blobs citados pelo banco ausentes depois da varredura da abertura: ${missing.join(', ')}`);
}
