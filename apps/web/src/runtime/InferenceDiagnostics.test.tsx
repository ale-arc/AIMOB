import { render, screen } from '@testing-library/react';
import type { RegressionMethodResult } from '@aimob/contracts';
import { expect, it } from '#test';
import { InferenceDiagnosticsPanel } from './InferenceDiagnostics';

const contract = { version: '1.0.0', sha256: 'c'.repeat(64) };

it('mostra White, BG candidato e F robusto da referência sem afirmar qualificação', () => {
  const result = {
    diagnostics_contract: contract,
    diagnostics: {
      homoscedasticity: {
        details: {
          tests: {
            breusch_pagan: { statistic: 0.5, p_value: 0.48, degrees_of_freedom: 1, execution_status: 'completed' },
            white: { statistic: 2.37, p_value: 0.305, degrees_of_freedom: 2, execution_status: 'completed' },
          },
        },
      },
      autocorrelation: {
        details: {
          tests: {
            durbin_watson: {
              statistic: 2.5,
              inferential_unavailable_reason: 'Valor-p DW indisponível.',
            },
            breusch_godfrey: {
              statistic: null,
              candidate_p_value: null,
              degrees_of_freedom: 1,
              execution_status: 'skipped',
              inferential_unavailable_reason: 'Sequência serial não declarada.',
            },
          },
        },
      },
    },
    robust_inference: {
      referenceEstimator: 'HC1',
      estimators: {
        HC1: {
          jointTest: {
            statistic: 22.45,
            pValue: 0.0178,
            dfNumerator: 1,
            dfDenominator: 3,
            executionStatus: 'completed',
          },
        },
      },
    },
    compliance: { robust_comparison: { estimator: 'HC1', model_status: 'agreement' } },
  } as unknown as RegressionMethodResult;
  render(<InferenceDiagnosticsPanel result={result} />);
  expect(screen.getByText('White (auxiliar quadrática completa)')).toBeTruthy();
  expect(screen.getByText('F de Wald robusto (HC1)')).toBeTruthy();
  expect(screen.getByText('1; 3')).toBeTruthy();
  expect(screen.getByText('Sequência serial não declarada.')).toBeTruthy();
  expect(screen.getByText(/não\s+estabelecem qualificação estatística/)).toBeTruthy();
  expect(screen.getByText(/Concordância/)).toBeTruthy();
});

it('não exibe nada para execução sem o contrato de diagnósticos', () => {
  const { container } = render(
    <InferenceDiagnosticsPanel result={{} as RegressionMethodResult} />,
  );
  expect(container.textContent).toBe('');
});
