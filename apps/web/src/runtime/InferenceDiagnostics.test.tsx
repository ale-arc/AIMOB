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

function serialResult(breusch_godfrey: Record<string, unknown>) {
  return {
    diagnostics_contract: { version: '1.1.0', sha256: 'd'.repeat(64) },
    diagnostics: {
      homoscedasticity: { details: { tests: {} } },
      autocorrelation: { details: { tests: { durbin_watson: { statistic: 1.4 }, breusch_godfrey } } },
    },
    robust_inference: { referenceEstimator: 'HC3', estimators: {} },
    compliance: {},
  } as unknown as RegressionMethodResult;
}

it('mostra o BG LM(1) qualificado com valor-p e decisão contra o alpha serial', () => {
  render(
    <InferenceDiagnosticsPanel
      result={serialResult({
        qualification: 'established_by_reference_campaign',
        execution_status: 'completed',
        statistic: 6.4397,
        p_value: 0.01116,
        significance_level: 0.05,
        conditional_hypothesis_result: 'rejected',
      })}
    />,
  );
  expect(screen.getByText('Breusch-Godfrey LM(1) — teste inferencial qualificado')).toBeTruthy();
  expect(screen.getByText(/valor-p 0,01116/)).toBeTruthy();
  expect(screen.getByText(/rejeita a ausência de autocorrelação de primeira ordem/)).toBeTruthy();
  expect(screen.queryByText('Breusch-Godfrey (ordem 1)')).toBeNull();
});

it('BG qualificado fora do escopo admitido mostra o motivo, sem valor-p', () => {
  render(
    <InferenceDiagnosticsPanel
      result={serialResult({
        qualification: 'established_by_reference_campaign',
        execution_status: 'skipped',
        statistic: null,
        p_value: null,
        unavailable_reason: 'A sequência serial tem espaçamento irregular.',
      })}
    />,
  );
  expect(screen.getByText(/Sem valor-p: A sequência serial tem espaçamento irregular\./)).toBeTruthy();
  expect(screen.queryByText(/valor-p \d/)).toBeNull();
});

it('não exibe nada para execução sem o contrato de diagnósticos', () => {
  const { container } = render(
    <InferenceDiagnosticsPanel result={{} as RegressionMethodResult} />,
  );
  expect(container.textContent).toBe('');
});

it('leitura ausente mostra o motivo publicado e todo cabeçalho tem scope', () => {
  const { container } = render(
    <InferenceDiagnosticsPanel
      result={serialResult({
        statistic: null,
        candidate_p_value: null,
        execution_status: 'skipped',
        inferential_unavailable_reason: 'Sequência serial não declarada.',
      })}
    />,
  );
  const row = screen.getByRole('rowheader', { name: 'Breusch-Godfrey (ordem 1)' }).closest('tr')!;
  const cells = row.querySelectorAll('td');
  expect(cells[0]).toHaveTextContent('Indisponível: Sequência serial não declarada.');
  expect(cells[1]).toHaveTextContent('Indisponível: Sequência serial não declarada.');
  const white = screen.getByRole('rowheader', { name: /White/ }).closest('tr')!;
  expect(white.querySelector('td')).toHaveTextContent('Indisponível: leitura não publicada pelo motor');
  expect(container.textContent).not.toContain('—');
  for (const header of container.querySelectorAll('th')) expect(header).toHaveAttribute('scope');
});
