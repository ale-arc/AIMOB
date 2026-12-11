import { vi as bunVi, type Mock } from 'bun:test';

import { restoreAllGlobals, stubGlobal } from './global-stubs.js';

export * from 'bun:test';

export const vi = Object.assign(bunVi, {
  mocked: <T extends (...args: never[]) => unknown>(value: T): Mock<T> => value as unknown as Mock<T>,
  stubGlobal,
  unstubAllGlobals: restoreAllGlobals,
});
