// Diz à CI quais trilhas rodar, com a mesma regra do gate local. Escreve `js=true|false` e
// `rust=true|false` em $GITHUB_OUTPUT. Roda em Node puro, sem `bun install`, para o job de escopo
// terminar em segundos. Precisa do histórico de origin/main (checkout com fetch-depth: 0).
import { appendFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { changedFiles, ciScopeOf, JS, RUST } from './gate-scope.mjs';

const root = fileURLToPath(new URL('../../', import.meta.url));
const changed = changedFiles(root);
const reasons = ciScopeOf(changed);

console.log(changed ? `${changed.length} arquivo(s) mudado(s) contra origin/main.` : 'Sem diff contra origin/main: gate completo.');
const lines = [JS, RUST].map(lane => {
  console.log(`  ${lane}: ${reasons.has(lane) ? `roda${reasons.get(lane) ? ` (por ${reasons.get(lane)})` : ''}` : 'dispensada'}`);
  return `${lane}=${reasons.has(lane)}`;
});
if (process.env.GITHUB_OUTPUT) appendFileSync(process.env.GITHUB_OUTPUT, `${lines.join('\n')}\n`);
