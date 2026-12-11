import { execFileSync } from 'node:child_process';
import { chmodSync, lstatSync, mkdirSync, readFileSync, unlinkSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('../../', import.meta.url));
// O conteúdo identifica o hook AIMOB: mudá-lo faria os hooks já instalados parecerem alheios.
const hook = '#!/bin/sh\n# AIMOB: gate local opcional\nroot=$(git rev-parse --show-toplevel) || exit 1\ncd "$root" || exit 1\nexec bun run verify:local\n';
const args = process.argv.slice(2);
const action = args[0];
// --soft serve ao postinstall: nada que impeça a instalação de dependências vira falha.
const soft = action === 'install' && args[1] === '--soft' && args.length === 2;

function existing(target) {
  try {
    return lstatSync(target);
  } catch (error) {
    if (error.code === 'ENOENT') return null;
    throw error;
  }
}

try {
  if (!['install', 'remove'].includes(action) || (args.length !== 1 && !soft)) throw new Error('Uso: hooks.mjs install [--soft] | remove');
  let gitHooks;
  try {
    // Dentro de um hook o Git exporta GIT_DIR e afins do repositório que o disparou; herdados,
    // fariam o -C ser ignorado e o script instalar ou apagar o hook de outro repositório.
    const env = Object.fromEntries(Object.entries(process.env).filter(([name]) => !name.startsWith('GIT_')));
    gitHooks = execFileSync('git', ['-C', root, 'rev-parse', '--git-path', 'hooks'], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'], env }).trim();
  } catch (error) {
    if (soft) {
      console.log('Fora de um repositório Git; hook pre-push não instalado.');
      process.exit(0);
    }
    throw error;
  }
  const hooks = resolve(root, gitHooks);
  const target = join(hooks, 'pre-push');
  const stat = existing(target);
  if (stat) {
    if (!stat.isFile() || readFileSync(target, 'utf8') !== hook) {
      const message = `Hook existente preservado: ${target}. Faça a integração manual; nenhum arquivo foi alterado.`;
      if (soft) {
        console.warn(message);
        process.exit(0);
      }
      throw new Error(message);
    }
    if (action === 'remove') {
      unlinkSync(target);
      console.log(`Hook AIMOB removido: ${target}`);
    } else {
      chmodSync(target, 0o755);
      console.log(`Hook AIMOB já instalado: ${target}`);
    }
  } else if (action === 'install') {
    mkdirSync(hooks, { recursive: true });
    writeFileSync(target, hook, { flag: 'wx', mode: 0o755 });
    console.log(`Hook AIMOB instalado: ${target}`);
  } else {
    console.log('Hook AIMOB não está instalado; nada a remover.');
  }
} catch (error) {
  console.error(error.message);
  process.exitCode = 1;
}
