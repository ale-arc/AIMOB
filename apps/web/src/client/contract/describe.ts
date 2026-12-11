import { describe, it } from '#test';
import type { AimobClient } from '../types';
import { aimobClientContractCases } from './cases';

/**
 * Registers the behavioral contract of `AimobClient` as one test per case. Every implementation
 * the UI can be given passes it: `make` returns a fresh client for each case.
 */
export function describeAimobClientContract(name: string, make: () => AimobClient): void {
  describe(`contrato de comportamento do AimobClient: ${name}`, () => {
    for (const contractCase of aimobClientContractCases) {
      it(contractCase.name, () => contractCase.run(make()));
    }
  });
}
