import * as matchers from '@testing-library/jest-dom/matchers';
import { cleanup } from '@testing-library/react';
import { afterEach, beforeEach, expect, vi } from 'bun:test';

import { restoreAllGlobals, stubGlobal } from './global-stubs.js';

expect.extend(matchers);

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
