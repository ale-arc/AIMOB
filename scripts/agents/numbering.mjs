// Duas branches paralelas podem pegar o mesmo "próximo número livre" com nomes de arquivo diferentes,
// e o Git junta as duas sem conflito: foi assim que dois ADRs 0050 entraram na main. O `check` roda
// sempre, no `verify:local` e no job de escopo da CI, porque uma mudança só em `docs/` não roda
// nenhuma trilha. Node puro, como o ci-scope.mjs.
import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const ADRS = 'docs/adr';
const PROFILES = 'normative/profiles';

const filesIn = (root, folder, extension) => readdirSync(join(root, folder)).filter(name => name.endsWith(extension)).sort();

function adrNumbers(root) {
  return filesIn(root, ADRS, '.md')
    .map(name => ({ id: name.match(/^\d{4}(?=-)/)?.[0], file: `${ADRS}/${name}` }))
    .filter(({ id }) => id)
    .map(({ id, file }) => ({ id: `ADR ${id}`, file }));
}

// Manifestos e esquemas moram na mesma pasta e não têm `profileVersion` na raiz.
function profileVersions(root) {
  return filesIn(root, PROFILES, '.json')
    .map(name => ({ file: `${PROFILES}/${name}`, ...JSON.parse(readFileSync(join(root, PROFILES, name), 'utf8')) }))
    .filter(({ profileId, profileVersion }) => profileId && profileVersion)
    .map(({ profileId, profileVersion, file }) => ({ id: `perfil ${profileId} ${profileVersion}`, file }));
}

/** Números usados por mais de um arquivo, cada um com os arquivos que o usam. */
export function duplicateNumbers(root) {
  const files = new Map();
  for (const { id, file } of [...adrNumbers(root), ...profileVersions(root)]) {
    files.set(id, [...(files.get(id) ?? []), file]);
  }
  return [...files].filter(([, used]) => used.length > 1).map(([id, used]) => ({ id, files: used }));
}

function main() {
  const duplicates = duplicateNumbers(process.cwd());
  if (duplicates.length === 0) {
    console.log('Numeração: nenhum ADR ou perfil normativo repetido.');
    return 0;
  }
  for (const { id, files } of duplicates) console.error(`${id} repetido: ${files.join(', ')}`);
  console.error('Renumere o que ainda não está na origin/main para o próximo número livre, no nome e no conteúdo, e atualize as citações.');
  return 1;
}

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) process.exit(main());
