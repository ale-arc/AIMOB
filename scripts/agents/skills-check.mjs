import { existsSync, readdirSync, readFileSync, statSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('../../', import.meta.url));
const object = value => value !== null && typeof value === 'object' && !Array.isArray(value);
const skillDirectories = dir => existsSync(dir) ? readdirSync(dir, { withFileTypes: true }).filter(entry => entry.isDirectory()).map(entry => entry.name) : [];
try {
  const lock = JSON.parse(readFileSync(join(root, 'skills-lock.json'), 'utf8'));
  if (!object(lock) || lock.version !== 1 || !object(lock.skills)) throw new Error('skills-lock.json inválido: esperado version 1 e objeto skills.');
  try {
    if (!statSync(join(root, '.agents/skills')).isDirectory()) throw new Error('diretório ausente');
  } catch {
    throw new Error('Instalação local de skills ausente ou inacessível. Instale as skills do projeto antes de executar skills:check; o gate de código é independente.');
  }
  const failures = [];
  for (const [name, entry] of Object.entries(lock.skills)) {
    if (!/^[a-zA-Z0-9][a-zA-Z0-9._-]*$/.test(name) || !object(entry) ||
        !['source', 'sourceType', 'computedHash'].every(field => typeof entry[field] === 'string' && entry[field].trim()) ||
        (entry.sourceType === 'github' && !(typeof entry.skillPath === 'string' && entry.skillPath.trim())) ||
        !/^[a-f0-9]{64}$/i.test(entry.computedHash)) {
      failures.push(`Registro inválido: ${name}`);
      continue;
    }
    const file = join(root, '.agents/skills', name, 'SKILL.md');
    try {
      if (!statSync(file).isFile()) throw new Error('não é arquivo');
    } catch {
      failures.push(`Arquivo de skill ausente ou inacessível: ${name} (${file})`);
    }
  }
  // .claude/skills é versionado para o Claude; o registro continua sendo a fonte única dos nomes.
  for (const name of skillDirectories(join(root, '.claude/skills'))) {
    if (!Object.hasOwn(lock.skills, name)) failures.push(`Skill versionada em .claude/skills sem registro em skills-lock.json: ${name}`);
  }
  if (failures.length) throw new Error(failures.join('\n'));
  console.log(`Integridade de skills aprovada: ${Object.keys(lock.skills).length} registros; arquivos locais extras preservados.`);
} catch (error) {
  console.error(error.message);
  process.exitCode = 1;
}