import { describe, expect, it } from '#test';
import { Schema } from 'effect';
import fixtures from '../../../../protocols/ipc/0.1.0/wire-fixtures.json';
import { ipcCommands, type IpcCommand } from './ipc-commands';
import { clientSchemas } from './types';

/**
 * The wire contract the desktop core records (`protocols/ipc/0.1.0/README.md`), decoded by the
 * schemas the `TauriClient` applies: the arguments of every command, one real response per key
 * and the variants of each response its Rust type admits. Extra fields fail too: a field the
 * other side sends and this one does not declare is drift, not tolerance.
 */
interface WireFixtures {
  commands: Record<string, { args: unknown; response: string }>;
  exceptions: Record<string, string>;
  responses: Record<string, unknown>;
  variants: Record<string, unknown[]>;
}

const { commands, exceptions, responses, variants } = fixtures as unknown as WireFixtures;
const strict = { onExcessProperty: 'error' } as const;

function decode(schema: Schema.Top, value: unknown): void {
  Schema.decodeUnknownSync(schema as unknown as Schema.Codec<unknown, unknown>)(value, strict);
}

function responseSchema(key: string): Schema.Top {
  return clientSchemas[key as keyof typeof clientSchemas];
}

describe('contrato de fio do IPC', () => {
  it('cobre os comandos que o cliente chama, salvo as exceções com motivo', () => {
    const called = Object.keys(ipcCommands).filter(name => !(name in exceptions));
    expect(Object.keys(commands).sort()).toEqual(called.sort());
  });

  it('cobre só chaves que o cliente decodifica', () => {
    const keys = [...Object.keys(responses), ...Object.keys(variants)];
    expect(keys.filter(key => !(key in clientSchemas))).toEqual([]);
  });

  for (const [name, fixture] of Object.entries(commands)) {
    it(`${name}: o cliente envia os argumentos que o núcleo lê e decodifica a resposta`, () => {
      const declared = ipcCommands[name as IpcCommand];
      expect(declared, `${name} não está em ipcCommands`).toBeDefined();
      expect(fixture.response).toBe(declared.response);
      decode(declared.args, fixture.args);
    });
  }

  for (const [key, response] of Object.entries(responses)) {
    it(`decodifica ${key} como o núcleo o envia`, () => {
      decode(responseSchema(key), response);
    });
  }

  for (const [key, list] of Object.entries(variants)) {
    it(`decodifica as ${list.length} variantes de ${key} que o tipo Rust admite`, () => {
      list.forEach((variant, index) => {
        try {
          decode(responseSchema(key), variant);
        } catch (error) {
          throw new Error(`variante ${index} de ${key}: ${String(error)}`, { cause: error });
        }
      });
    });
  }
});
