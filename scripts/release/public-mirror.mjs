// Publica a main interna no repositório aberto como um commit novo, sem o histórico interno.
// O conteúdo sai de `git archive`, que respeita os `export-ignore` do `.gitattributes`. Antes de
// qualquer envio, a exportação é varrida atrás dos termos de `public-denylist.txt` (que também fica
// fora da exportação) e do e-mail do `git config`; um termo encontrado aborta tudo.
//
//   bun run release:public              simula: exporta, confere e mostra o que mudaria
//   bun run release:public -- --push    faz o mesmo e envia o commit para a main pública
//   opções: --ref <ref> (padrão origin/main)  --message <texto>
import { spawnSync } from 'node:child_process';
import { cpSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, statSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, relative } from 'node:path';
import { fileURLToPath } from 'node:url';

export const PUBLIC_REMOTE = 'https://github.com/ale-arc/AIMOB.git';
export const DENYLIST = 'scripts/release/public-denylist.txt';

/** Termos da lista, um por linha, em minúsculas; linhas vazias e `#` são ignoradas. */
export function readDenylist(text) {
  return text.split(/\r?\n/).map(line => line.trim().toLowerCase()).filter(line => line && !line.startsWith('#'));
}

/** Arquivos de texto sob `dir` (fora de `.git`) que contêm algum termo, sem distinguir caixa. */
export function findLeaks(dir, terms) {
  const leaks = [];
  const walk = current => {
    for (const name of readdirSync(current)) {
      if (name === '.git') continue;
      const path = join(current, name);
      if (statSync(path).isDirectory()) { walk(path); continue; }
      const bytes = readFileSync(path);
      if (bytes.includes(0)) continue;
      const text = bytes.toString('utf8').toLowerCase();
      for (const term of terms) if (text.includes(term)) leaks.push({ path: relative(dir, path).replaceAll('\\', '/'), term });
    }
  };
  walk(dir);
  return leaks;
}

export function parseArgs(argv) {
  const options = { push: false, ref: 'origin/main', message: null };
  for (let index = 0; index < argv.length; index++) {
    const arg = argv[index];
    if (arg === '--push') options.push = true;
    else if (arg === '--ref' || arg === '--message') {
      const value = argv[++index];
      if (!value) throw new Error(`${arg} exige um valor.`);
      options[arg.slice(2)] = value;
    } else throw new Error(`Opção desconhecida: ${arg}`);
  }
  return options;
}

/** Mesmo repositório, com ou sem `.git` e barra final, sem distinguir caixa. */
export function sameRemote(a, b) {
  const normal = url => url.trim().toLowerCase().replace(/\/+$/, '').replace(/\.git$/, '');
  return normal(a) === normal(b);
}

function run(cwd, command, args) {
  const result = spawnSync(command, args, { cwd, encoding: 'utf8', maxBuffer: 64 * 1024 * 1024 });
  if (result.status !== 0) throw new Error(`${command} ${args.join(' ')} falhou:\n${result.stderr || result.stdout}`);
  return result.stdout.trim();
}

function publish(root, options) {
  const origin = run(root, 'git', ['remote', 'get-url', 'origin']);
  if (sameRemote(origin, PUBLIC_REMOTE)) throw new Error('O origin aponta para o repositório público; rode a partir do checkout interno.');
  run(root, 'git', ['fetch', '--quiet', 'origin']);
  const sha = run(root, 'git', ['rev-parse', '--short', `${options.ref}^{commit}`]);

  const work = mkdtempSync(join(tmpdir(), 'aimob-public-'));
  try {
    const exported = join(work, 'export');
    mkdirSync(exported);
    run(root, 'git', ['archive', '--format=tar', '-o', join(work, 'export.tar'), options.ref]);
    run(work, 'tar', ['-xf', 'export.tar', '-C', 'export']);

    const terms = readDenylist(run(root, 'git', ['show', `${options.ref}:${DENYLIST}`]));
    const email = spawnSync('git', ['config', 'user.email'], { cwd: root, encoding: 'utf8' }).stdout.trim().toLowerCase();
    if (email && !email.endsWith('@users.noreply.github.com')) terms.push(email);
    const leaks = findLeaks(exported, terms);
    if (leaks.length) {
      for (const leak of leaks) console.error(`  ${leak.path}: "${leak.term}"`);
      throw new Error(`A exportação de ${sha} contém ${leaks.length} ocorrência(s) proibida(s); nada foi publicado.`);
    }
    console.log(`Exportação de ${options.ref} (${sha}) sem termos proibidos.`);

    const mirror = join(work, 'mirror');
    run(work, 'git', ['-c', 'core.autocrlf=false', 'clone', '--quiet', '--depth', '1', PUBLIC_REMOTE, 'mirror']);
    for (const name of readdirSync(mirror)) if (name !== '.git') rmSync(join(mirror, name), { recursive: true, force: true });
    cpSync(exported, mirror, { recursive: true });
    run(mirror, 'git', ['add', '-A']);
    if (!run(mirror, 'git', ['status', '--porcelain'])) {
      console.log('O repositório público já está igual a esta versão; nada a publicar.');
      return;
    }
    console.log(run(mirror, 'git', ['diff', '--cached', '--stat']).split('\n').slice(-15).join('\n'));

    const author = run(root, 'gh', ['api', 'user', '--jq', '"\\(.login)\\t\\(.id)+\\(.login)@users.noreply.github.com"']).split('\t');
    const message = options.message ?? `chore: sincroniza com a versão interna de ${new Date().toISOString().slice(0, 10)}`;
    run(mirror, 'git', ['-c', `user.name=${author[0]}`, '-c', `user.email=${author[1]}`, 'commit', '--quiet', '-m', message]);
    if (!options.push) {
      console.log(`\nSimulação: commit "${message}" preparado e não enviado. Rode com --push para publicar.`);
      return;
    }
    run(mirror, 'git', ['push', '--quiet', 'origin', 'HEAD:main']);
    console.log(`\nPublicado em ${PUBLIC_REMOTE.replace(/\.git$/, '')}: "${message}".`);
  } finally {
    rmSync(work, { recursive: true, force: true });
  }
}

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) {
  try {
    publish(fileURLToPath(new URL('../../', import.meta.url)), parseArgs(process.argv.slice(2)));
  } catch (error) {
    console.error(error.message);
    process.exit(1);
  }
}
