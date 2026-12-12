import * as matchers from '@testing-library/jest-dom/matchers';
import { cleanup, configure } from '@testing-library/react';
import { afterEach, beforeEach, expect, setDefaultTimeout, vi } from 'bun:test';

import { restoreAllGlobals, stubGlobal } from './global-stubs.js';

expect.extend(matchers);

// Uma tela leva décimos de segundo com a máquina livre, mas divide a CPU com o cargo da trilha Rust e
// com os gates de outras worktrees. Com a CPU saturada, o teste mais lento levou 20 s, e os 33 que
// passaram dos 5 s padrão do bun:test se espalhavam por 17 arquivos; por isso o limite é da suíte, e
// não de cada teste. Os dois só são consumidos por inteiro quando o teste vai falhar.
setDefaultTimeout(30_000);
// Espera de cada `waitFor`/`findBy`, de 1 s por padrão. Fica bem abaixo do limite do teste, para a
// falha mostrar o elemento que faltou, e não só o tempo esgotado.
configure({ asyncUtilTimeout: 5_000 });

beforeEach(() => {
  stubGlobal('fetch', () => Promise.reject(new TypeError('fetch failed')));
});

afterEach(() => {
  vi.useRealTimers();
  cleanup();
  vi.restoreAllMocks();
  restoreAllGlobals();
  // Recuperação local da edição vive na Web Storage: cada teste parte de um dispositivo limpo.
  window.localStorage.clear();
});

class ResizeObserverMock {
  observe() {}
  unobserve() {}
  disconnect() {}
}

globalThis.ResizeObserver = ResizeObserverMock;
