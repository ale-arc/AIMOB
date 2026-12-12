// Vagas do gate local: quantos gates rodam ao mesmo tempo na máquina, somando todas as worktrees e
// checkouts. Cada vaga é um arquivo SQLite vazio, e ocupá-la é manter nele uma transação de escrita
// aberta. A trava é do sistema operacional: só um processo a obtém, e ela some com ele, seja qual
// for a saída (fim normal, erro, Ctrl+C, processo morto). Por isso não há PID a conferir, que o
// Windows reaproveita, nem limpeza a fazer.
import { Database } from 'bun:sqlite';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { join } from 'node:path';

// Medido em docs/agents/local-workflow.md, "Limite de gates simultâneos".
export const DEFAULT_LIMIT = 2;
const POLL_MS = 1000;
// Com a espera longa, a linha se repete para ninguém tomar o gate por travado.
const REMINDER_MS = 60000;

// Fica na pasta do usuário, e não em `%LOCALAPPDATA%` ou na pasta temporária, que mudam conforme o
// programa que abriu o terminal. `AIMOB_GATE_SLOTS_DIR` dá aos testes uma pasta própria.
const slotsDirectory = () => process.env.AIMOB_GATE_SLOTS_DIR || join(homedir(), '.aimob-gate');

// Lê `AIMOB_GATE_LIMIT`. Só um inteiro a partir de 1 vale; o resto fica no padrão, com aviso, para
// um erro de digitação não virar limite zero, que travaria todos os gates, nem gate sem limite.
export function gateLimit(value = process.env.AIMOB_GATE_LIMIT) {
  if (!value) return DEFAULT_LIMIT;
  if (/^0*[1-9]\d*$/.test(value)) return Number(value);
  console.warn(`AIMOB_GATE_LIMIT inválida: "${value}". Use um inteiro a partir de 1; valendo o padrão, ${DEFAULT_LIMIT}.`);
  return DEFAULT_LIMIT;
}

// A conexão que segura a vaga. Sem esta referência, o coletor de lixo a fecharia e soltaria a trava.
let held = null;

function occupy(path) {
  const database = new Database(path, { create: true });
  try {
    // IMMEDIATE em vez de EXCLUSIVE: de dois que pedem juntos, um sempre consegue.
    database.exec('BEGIN IMMEDIATE');
    return database;
  } catch (error) {
    database.close();
    if (error.code?.startsWith('SQLITE_BUSY')) return null;
    throw error;
  }
}

// Quem ocupa a vaga, para a mensagem de espera. É só informação: quem decide é a trava. Entre a
// tomada da vaga e a gravação deste arquivo, ele falta ou ainda descreve o dono anterior.
function describeOwner(ownerPath) {
  try {
    const { root, pid, since } = JSON.parse(readFileSync(ownerPath, 'utf8'));
    return `${root} (PID ${pid}), desde ${new Date(since).toLocaleString('pt-BR')}`;
  } catch {
    return 'gate ainda não identificado';
  }
}

function recordOwner(ownerPath, root) {
  try {
    writeFileSync(ownerPath, `${JSON.stringify({ root, pid: process.pid, since: new Date().toISOString() })}\n`);
  } catch {
    // A vaga já está ocupada; só a mensagem de quem esperar por ela fica sem o nome.
  }
}

// Tenta ocupar a primeira vaga livre. Sem nenhuma, `owners` descreve quem ocupa cada uma.
function tryTake(directory, limit, root) {
  const owners = [];
  for (let slot = 1; slot <= limit; slot++) {
    const ownerPath = join(directory, `vaga-${slot}.json`);
    held = occupy(join(directory, `vaga-${slot}.sqlite`));
    if (held) {
      recordOwner(ownerPath, root);
      return { taken: true, owners };
    }
    owners.push(describeOwner(ownerPath));
  }
  return { taken: false, owners };
}

// Espera uma vaga e a ocupa até o fim do processo. Devolve quantos milissegundos esperou, zero se
// havia vaga. Não há fila: quando uma vaga é liberada, fica com ela quem tentar primeiro.
export async function waitForSlot(root, limit = gateLimit()) {
  const started = Date.now();
  let shown = '';
  let shownAt = 0;
  try {
    const directory = slotsDirectory();
    mkdirSync(directory, { recursive: true });
    for (;;) {
      const { taken, owners } = tryTake(directory, limit, root);
      if (taken) return shown ? Date.now() - started : 0;
      const text = owners.map(owner => `  - ${owner}`).join('\n');
      if (text !== shown || Date.now() - shownAt >= REMINDER_MS) {
        console.log(`\nEsperando vaga há ${Math.round((Date.now() - started) / 1000)}s (limite de ${limit} por vez nesta máquina). Em andamento:\n${text}`);
        shown = text;
        shownAt = Date.now();
      }
      await new Promise(done => setTimeout(done, POLL_MS));
    }
  } catch (error) {
    // O limite só poupa a máquina. Sem conseguir usar a pasta de vagas, o gate roda como antes dele.
    console.warn(`Sem limite de gates simultâneos nesta execução: ${error.message}`);
    return shown ? Date.now() - started : 0;
  }
}
