// Cliente W3C WebDriver mínimo para o `tauri-driver`: só os comandos que o roteiro usa.
// Evita uma dependência de teste inteira (WebdriverIO, Selenium) para uma dúzia de chamadas HTTP.

const ELEMENT = 'element-6066-11e4-a52e-4f735466cecf';

async function request(base, method, path, body) {
  const response = await fetch(`${base}${path}`, {
    method,
    headers: { 'content-type': 'application/json' },
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  const payload = await response.json().catch(() => ({}));
  if (!response.ok) {
    const { error, message } = payload.value ?? {};
    throw new Error(`WebDriver ${method} ${path}: ${error ?? response.status} ${message ?? ''}`.trim());
  }
  return payload.value;
}

/** Espera até `probe` devolver um valor verdadeiro; falha com a última causa ao estourar o prazo. */
export async function waitFor(description, probe, { timeoutMs = 30_000, intervalMs = 250 } = {}) {
  const deadline = Date.now() + timeoutMs;
  let lastError;
  while (Date.now() < deadline) {
    try {
      const value = await probe();
      if (value) return value;
    } catch (error) {
      lastError = error;
    }
    await new Promise(resolve => setTimeout(resolve, intervalMs));
  }
  throw new Error(`Tempo esgotado esperando ${description}${lastError ? `: ${lastError.message}` : ''}`);
}

/** Literal XPath seguro para qualquer texto (aspas simples e duplas). */
export function xpathLiteral(text) {
  if (!text.includes("'")) return `'${text}'`;
  return `concat(${text.split("'").map(part => `'${part}'`).join(`, "'", `)})`;
}

export async function startSession(base, application) {
  const value = await request(base, 'POST', '/session', {
    capabilities: { alwaysMatch: { 'tauri:options': { application } } },
  });
  return new Session(base, value.sessionId);
}

class Session {
  constructor(base, id) {
    this.base = base;
    this.id = id;
  }

  #call(method, path, body) {
    return request(this.base, method, `/session/${this.id}${path}`, body);
  }

  async find(xpath) {
    const found = await this.#call('POST', '/elements', { using: 'xpath', value: xpath });
    return found.map(element => element[ELEMENT]);
  }

  /** Espera um único elemento visível pelo XPath e devolve seu identificador. */
  async element(xpath, timeoutMs) {
    return waitFor(
      `o elemento ${xpath}`,
      async () => {
        for (const id of await this.find(xpath)) {
          if (await this.#call('GET', `/element/${id}/displayed`)) return id;
        }
        return undefined;
      },
      { timeoutMs },
    );
  }

  async click(xpath) {
    const id = await this.element(xpath);
    await waitFor(`${xpath} habilitado`, () => this.#call('GET', `/element/${id}/enabled`));
    await this.#call('POST', `/element/${id}/click`, {});
  }

  async type(xpath, text) {
    const id = await this.element(xpath);
    await this.#call('POST', `/element/${id}/clear`, {});
    await this.#call('POST', `/element/${id}/value`, { text });
  }

  async text(xpath, timeoutMs) {
    const id = await this.element(xpath, timeoutMs);
    return this.#call('GET', `/element/${id}/text`);
  }

  /** Executa `script` na página; `arguments` recebe `args` e, por último, o retorno assíncrono. */
  executeAsync(script, args = []) {
    return this.#call('POST', '/execute/async', { script, args });
  }

  execute(script, args = []) {
    return this.#call('POST', '/execute/sync', { script, args });
  }

  setScriptTimeout(ms) {
    return this.#call('POST', '/timeouts', { script: ms });
  }

  refresh() {
    return this.#call('POST', '/refresh', {});
  }

  close() {
    return request(this.base, 'DELETE', `/session/${this.id}`);
  }
}
