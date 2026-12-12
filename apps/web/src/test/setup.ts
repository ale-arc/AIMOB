import * as matchers from '@testing-library/jest-dom/matchers';
import { cleanup, configure } from '@testing-library/react';
import { afterEach, beforeEach, expect, vi } from 'bun:test';

import { restoreAllGlobals, stubGlobal } from './global-stubs.js';

expect.extend(matchers);

// Espera de cada `waitFor`/`findBy`, de 1 s por padrão, que não basta com a CPU disputada por outros
// gates. Fica bem abaixo do `--timeout` do script `test:suite`, para a falha mostrar o elemento que
// faltou, e não só o tempo esgotado.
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
