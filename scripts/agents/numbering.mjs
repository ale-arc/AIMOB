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

const ADR_NUMBER = /^\d{4}(?=-)/;

function adrNumbers(root) {
  return filesIn(root, ADRS, '.md')
    .filter(name => ADR_NUMBER.test(name))
    .map(name => ({ id: `ADR ${name.match(ADR_NUMBER)[0]}`, file: `${ADRS}/${name}` }));
}

/** ADRs cujo nome não começa por `NNNN-`: sem número legível, uma repetição passaria despercebida. */
export function unnumberedAdrs(root) {
  return filesIn(root, ADRS, '.md').filter(name => !ADR_NUMBER.test(name)).map(name => `${ADRS}/${name}`);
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
  const root = process.cwd();
  const duplicates = duplicateNumbers(root);
  const unnumbered = unnumberedAdrs(root);
  for (const { id, files } of duplicates) console.error(`${id} repetido: ${files.join(', ')}`);
  for (const file of unnumbered) console.error(`${file}: o nome de um ADR começa por quatro dígitos e hífen, como 0053-titulo.md.`);
  if (duplicates.length) {
    console.error('Renumere o que ainda não está na origin/main para o próximo número livre, no nome, no conteúdo e nas citações. Para um perfil, siga normative/profiles/README.md.');
  }
  if (duplicates.length || unnumbered.length) return 1;
  console.log('Numeração: nenhum ADR ou perfil normativo repetido.');
  return 0;
}

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) process.exit(main());
